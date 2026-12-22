use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::Stream;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncSeekExt, ReadBuf, SeekFrom};

const STREAM_CHUNK: usize = 128 * 1024;

pub(super) fn image_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("jpg")
        .to_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    }
}

pub(super) fn content_type_for_ext(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

struct FileStream {
    file: File,
    remaining: u64,
    buf: Box<[u8]>,
}

impl FileStream {
    fn new(file: File, remaining: u64) -> Self {
        Self {
            file,
            remaining,
            buf: vec![0u8; STREAM_CHUNK].into_boxed_slice(),
        }
    }
}

impl Stream for FileStream {
    type Item = std::io::Result<Bytes>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let me = self.get_mut();
        if me.remaining == 0 {
            return Poll::Ready(None);
        }

        let want = me.buf.len().min(me.remaining as usize);
        let mut read_buf = ReadBuf::new(&mut me.buf[..want]);
        match Pin::new(&mut me.file).poll_read(cx, &mut read_buf) {
            Poll::Ready(Ok(())) => {
                let filled = read_buf.filled().len();
                if filled == 0 {
                    return Poll::Ready(None);
                }
                me.remaining -= filled as u64;
                Poll::Ready(Some(Ok(Bytes::copy_from_slice(read_buf.filled()))))
            }
            Poll::Ready(Err(e)) => Poll::Ready(Some(Err(e))),
            Poll::Pending => Poll::Pending,
        }
    }
}

pub(crate) async fn serve_file_with_range(
    path: PathBuf,
    headers: HeaderMap,
    content_type: &str,
) -> Response {
    let meta = match tokio::fs::metadata(&path).await {
        Ok(m) => m,
        Err(_) => return (StatusCode::NOT_FOUND, "file missing").into_response(),
    };
    let len = meta.len();

    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_bytes_range)
        .map(|range| match range {
            ByteRange::From(start, end) => (start, end),
            ByteRange::Suffix(suffix) => {
                let start = len.saturating_sub(suffix);
                (start, Some(len.saturating_sub(1)))
            }
        });

    let mut file = match File::open(&path).await {
        Ok(f) => f,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "open failed").into_response(),
    };

    let (status, start, content_len) = match range {
        Some((start, end_inclusive)) => {
            if start >= len {
                return (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    [(header::CONTENT_RANGE, format!("bytes */{len}"))],
                    "range not satisfiable",
                )
                    .into_response();
            }
            let end = end_inclusive.unwrap_or(len - 1).min(len - 1);
            if end < start {
                return (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    [(header::CONTENT_RANGE, format!("bytes */{len}"))],
                    "range not satisfiable",
                )
                    .into_response();
            }
            if file.seek(SeekFrom::Start(start)).await.is_err() {
                return (StatusCode::INTERNAL_SERVER_ERROR, "seek failed").into_response();
            }
            (StatusCode::PARTIAL_CONTENT, Some(start), end - start + 1)
        }
        None => (StatusCode::OK, None, len),
    };

    let mut res = Response::new(Body::from_stream(FileStream::new(file, content_len)));
    *res.status_mut() = status;
    let res_headers = res.headers_mut();
    res_headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(content_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    if let Ok(value) = HeaderValue::from_str(&content_len.to_string()) {
        res_headers.insert(header::CONTENT_LENGTH, value);
    }
    if let Some(start) = start {
        let end = start + content_len - 1;
        if let Ok(value) = HeaderValue::from_str(&format!("bytes {start}-{end}/{len}")) {
            res_headers.insert(header::CONTENT_RANGE, value);
        }
    }
    res_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    res
}

enum ByteRange {
    From(u64, Option<u64>),
    Suffix(u64),
}

fn parse_bytes_range(header: &str) -> Option<ByteRange> {
    let s = header.strip_prefix("bytes=")?;
    let (start_s, end_s) = s.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        return Some(ByteRange::Suffix(suffix));
    }
    let start: u64 = start_s.trim().parse().ok()?;
    let end = if end_s.trim().is_empty() {
        None
    } else {
        Some(end_s.trim().parse().ok()?)
    };
    if let Some(e) = end
        && e < start
    {
        return None;
    }
    Some(ByteRange::From(start, end))
}
