-- v1 (legacy, kept for one-time migration)
create table if not exists public.sync_state (
  user_id uuid primary key references auth.users (id) on delete cascade,
  data jsonb not null default '{}'::jsonb,
  updated_at bigint not null
);
alter table public.sync_state enable row level security;
drop policy if exists "own sync state" on public.sync_state;
create policy "own sync state" on public.sync_state
  for all using (auth.uid() = user_id) with check (auth.uid() = user_id);

-- v2 normalized sync (portable data only; no local file paths/blobs)
create table if not exists public.sync_devices (
  user_id uuid not null references auth.users (id) on delete cascade,
  device_id uuid not null,
  name text not null default '',
  last_seen_at bigint not null default (extract(epoch from now())*1000)::bigint,
  primary key (user_id, device_id)
);

create table if not exists public.sync_settings (
  user_id uuid primary key references auth.users (id) on delete cascade,
  data jsonb not null default '{}'::jsonb,
  updated_at bigint not null default (extract(epoch from now())*1000)::bigint,
  updated_by uuid
);

create table if not exists public.sync_playlists (
  user_id uuid not null references auth.users (id) on delete cascade,
  playlist_id text not null,
  name text not null default '',
  cover text,
  position int not null default 0,
  created_at bigint not null default (extract(epoch from now())*1000)::bigint,
  updated_at bigint not null default (extract(epoch from now())*1000)::bigint,
  deleted_at bigint,
  updated_by uuid,
  primary key (user_id, playlist_id)
);

create table if not exists public.sync_playlist_items (
  user_id uuid not null references auth.users (id) on delete cascade,
  playlist_id text not null,
  item_id text not null, -- portable key, e.g. ytm:<videoId>
  position int not null default 0,
  payload jsonb not null default '{}'::jsonb, -- {id,title,artist,album,duration,cover,sourceUrl}
  updated_at bigint not null default (extract(epoch from now())*1000)::bigint,
  deleted_at bigint,
  updated_by uuid,
  primary key (user_id, playlist_id, item_id)
);

create table if not exists public.sync_taste (
  user_id uuid not null references auth.users (id) on delete cascade,
  track_key text not null, -- portable key, e.g. ytm:<videoId>
  liked boolean not null default false,
  liked_at bigint,
  plays int not null default 0,
  last_played_at bigint,
  payload jsonb not null default '{}'::jsonb, -- track metadata
  updated_at bigint not null default (extract(epoch from now())*1000)::bigint,
  deleted_at bigint,
  updated_by uuid,
  primary key (user_id, track_key)
);

create index if not exists sync_settings_updated_at_idx on public.sync_settings (user_id, updated_at);
create index if not exists sync_playlists_updated_at_idx on public.sync_playlists (user_id, updated_at);
create index if not exists sync_playlist_items_updated_at_idx on public.sync_playlist_items (user_id, updated_at);
create index if not exists sync_playlist_items_playlist_idx on public.sync_playlist_items (user_id, playlist_id);
create index if not exists sync_taste_updated_at_idx on public.sync_taste (user_id, updated_at);

alter table public.sync_devices enable row level security;
alter table public.sync_settings enable row level security;
alter table public.sync_playlists enable row level security;
alter table public.sync_playlist_items enable row level security;
alter table public.sync_taste enable row level security;

drop policy if exists "own sync devices" on public.sync_devices;
create policy "own sync devices" on public.sync_devices for all using (auth.uid() = user_id) with check (auth.uid() = user_id);
drop policy if exists "own sync settings" on public.sync_settings;
create policy "own sync settings" on public.sync_settings for all using (auth.uid() = user_id) with check (auth.uid() = user_id);
drop policy if exists "own sync playlists" on public.sync_playlists;
create policy "own sync playlists" on public.sync_playlists for all using (auth.uid() = user_id) with check (auth.uid() = user_id);
drop policy if exists "own sync playlist items" on public.sync_playlist_items;
create policy "own sync playlist items" on public.sync_playlist_items for all using (auth.uid() = user_id) with check (auth.uid() = user_id);
drop policy if exists "own sync taste" on public.sync_taste;
create policy "own sync taste" on public.sync_taste for all using (auth.uid() = user_id) with check (auth.uid() = user_id);

create or replace function public.touch_updated_at()
returns trigger language plpgsql as $$
begin
  new.updated_at = (extract(epoch from now())*1000)::bigint;
  return new;
end;
$$;

drop trigger if exists touch_sync_settings on public.sync_settings;
create trigger touch_sync_settings before update on public.sync_settings for each row execute function public.touch_updated_at();
drop trigger if exists touch_sync_playlists on public.sync_playlists;
create trigger touch_sync_playlists before update on public.sync_playlists for each row execute function public.touch_updated_at();
drop trigger if exists touch_sync_playlist_items on public.sync_playlist_items;
create trigger touch_sync_playlist_items before update on public.sync_playlist_items for each row execute function public.touch_updated_at();
drop trigger if exists touch_sync_taste on public.sync_taste;
create trigger touch_sync_taste before update on public.sync_taste for each row execute function public.touch_updated_at();
