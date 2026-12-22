use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tauri::Emitter;
use tokio::sync::{Mutex, Semaphore};

use crate::commands::types::*;
use crate::services::local::history;

use super::finalize::record_failure;
use super::fs::final_output_path;
use super::media::{CoverMap, emit_track};
use super::{CANCELLED_DOWNLOAD, DOWNLOAD_WORKERS};

mod download;
mod stream;
mod track;

pub(crate) use track::{TrackOutcome, process_track};

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_pass(
    queue: Arc<Mutex<VecDeque<usize>>>,
    collection: &Collection,
    settings: &Settings,
    user_data_dir: &Path,
    tmp: &Path,
    opts_matches: Option<&HashMap<String, Vec<SearchCandidate>>>,
    opts_picks: Option<&HashMap<String, i64>>,
    skip_ids: &HashSet<String>,
    ytdlp: &str,
    app_handle: &tauri::AppHandle,
    prefetched_covers: &CoverMap,
    summary: &Arc<Mutex<DownloadSummary>>,
    generation: u64,
    is_final_attempt: bool,
    retry_out: &Arc<Mutex<Vec<usize>>>,
) {
    let semaphore = Arc::new(Semaphore::new(DOWNLOAD_WORKERS));
    let history_lookup = Arc::new(history::HistoryLookup::load(user_data_dir));
    let mut handles = Vec::new();

    for _ in 0..DOWNLOAD_WORKERS {
        let queue = Arc::clone(&queue);
        let semaphore = Arc::clone(&semaphore);
        let summary = Arc::clone(summary);
        let retry_out = Arc::clone(retry_out);
        let collection = collection.clone();
        let settings = settings.clone();
        let user_data_dir = user_data_dir.to_path_buf();
        let tmp = tmp.to_path_buf();
        let opts_matches = opts_matches.cloned();
        let opts_picks = opts_picks.cloned();
        let skip_ids = skip_ids.clone();
        let ytdlp = ytdlp.to_string();
        let app = app_handle.clone();
        let prefetched_covers = Arc::clone(prefetched_covers);
        let history_lookup = Arc::clone(&history_lookup);

        handles.push(tokio::spawn(async move {
            let _permit = match semaphore.acquire().await {
                Ok(p) => p,
                Err(_) => return,
            };
            loop {
                if CANCELLED_DOWNLOAD.load(Ordering::Relaxed) {
                    break;
                }
                let idx = {
                    let mut q = queue.lock().await;
                    q.pop_front()
                };
                let idx = match idx {
                    Some(i) => i,
                    None => break,
                };

                let outcome = process_track(
                    idx,
                    &collection,
                    &settings,
                    &user_data_dir,
                    &tmp,
                    opts_matches.as_ref(),
                    opts_picks.as_ref(),
                    &skip_ids,
                    &ytdlp,
                    &app,
                    &prefetched_covers,
                    &history_lookup,
                    generation,
                )
                .await;

                let track = &collection.tracks[idx];
                match outcome {
                    TrackOutcome::Done => {
                        summary.lock().await.done += 1;
                    }
                    TrackOutcome::Skipped => {
                        summary.lock().await.skipped += 1;
                    }
                    TrackOutcome::Cancelled => {
                        summary.lock().await.cancelled = true;
                    }
                    TrackOutcome::Failed { message, used_url } => {
                        if is_final_attempt {
                            summary.lock().await.failed += 1;
                            emit_track(&app, track, TrackStatus::Error, 0.0, Some(&message));
                            let final_path = final_output_path(track, &settings);
                            record_failure(
                                &user_data_dir,
                                track,
                                &final_path,
                                used_url.as_deref(),
                                &message,
                            );
                        } else {
                            emit_track(&app, track, TrackStatus::Queued, 0.0, Some("retryingΓÇª"));
                            retry_out.lock().await.push(idx);
                        }
                    }
                }
                {
                    let s = summary.lock().await;
                    let _ = app.emit("vynl:dl", DownloadEvent::Summary { payload: s.clone() });
                }
            }
        }));
    }

    for h in handles {
        let _ = h.await;
    }
}
