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

-- Atomic v2 push RPC: applies settings/playlists/items/taste in one transaction.
create or replace function public.sync_v2_push(
  p_settings jsonb default null,
  p_playlists jsonb default '[]'::jsonb,
  p_items jsonb default '[]'::jsonb,
  p_taste jsonb default '[]'::jsonb
)
returns jsonb
language plpgsql
security invoker
as $$
declare
  uid uuid := auth.uid();
  r jsonb;
begin
  if uid is null then
    raise exception 'not authenticated';
  end if;

  if p_settings is not null then
    insert into public.sync_settings (user_id, data, updated_at, updated_by)
    values (
      uid,
      coalesce(p_settings->'data', '{}'::jsonb),
      coalesce((p_settings->>'updated_at')::bigint, (extract(epoch from now())*1000)::bigint),
      nullif(p_settings->>'updated_by','')::uuid
    )
    on conflict (user_id) do update set
      data = excluded.data,
      updated_at = greatest(public.sync_settings.updated_at, excluded.updated_at),
      updated_by = excluded.updated_by;
  end if;

  for r in select * from jsonb_array_elements(coalesce(p_playlists,'[]'::jsonb))
  loop
    insert into public.sync_playlists (user_id, playlist_id, name, cover, position, created_at, updated_at, deleted_at, updated_by)
    values (
      uid,
      r->>'playlist_id',
      coalesce(r->>'name',''),
      r->>'cover',
      coalesce((r->>'position')::int,0),
      coalesce((r->>'created_at')::bigint, (extract(epoch from now())*1000)::bigint),
      coalesce((r->>'updated_at')::bigint, (extract(epoch from now())*1000)::bigint),
      (r->>'deleted_at')::bigint,
      nullif(r->>'updated_by','')::uuid
    )
    on conflict (user_id, playlist_id) do update set
      name = excluded.name,
      cover = excluded.cover,
      position = excluded.position,
      updated_at = greatest(public.sync_playlists.updated_at, excluded.updated_at),
      deleted_at = case
        when excluded.deleted_at is null then public.sync_playlists.deleted_at
        when public.sync_playlists.deleted_at is null then excluded.deleted_at
        else greatest(public.sync_playlists.deleted_at, excluded.deleted_at)
      end,
      updated_by = excluded.updated_by;
  end loop;

  for r in select * from jsonb_array_elements(coalesce(p_items,'[]'::jsonb))
  loop
    insert into public.sync_playlist_items (user_id, playlist_id, item_id, position, payload, updated_at, deleted_at, updated_by)
    values (
      uid,
      r->>'playlist_id',
      r->>'item_id',
      coalesce((r->>'position')::int,0),
      coalesce(r->'payload','{}'::jsonb),
      coalesce((r->>'updated_at')::bigint, (extract(epoch from now())*1000)::bigint),
      (r->>'deleted_at')::bigint,
      nullif(r->>'updated_by','')::uuid
    )
    on conflict (user_id, playlist_id, item_id) do update set
      position = excluded.position,
      payload = case when excluded.deleted_at is null then excluded.payload else public.sync_playlist_items.payload end,
      updated_at = greatest(public.sync_playlist_items.updated_at, excluded.updated_at),
      deleted_at = case
        when excluded.deleted_at is null then public.sync_playlist_items.deleted_at
        when public.sync_playlist_items.deleted_at is null then excluded.deleted_at
        else greatest(public.sync_playlist_items.deleted_at, excluded.deleted_at)
      end,
      updated_by = excluded.updated_by;
  end loop;

  for r in select * from jsonb_array_elements(coalesce(p_taste,'[]'::jsonb))
  loop
    insert into public.sync_taste (user_id, track_key, liked, liked_at, plays, last_played_at, payload, updated_at, deleted_at, updated_by)
    values (
      uid,
      r->>'track_key',
      coalesce((r->>'liked')::boolean, false),
      (r->>'liked_at')::bigint,
      coalesce((r->>'plays')::int,0),
      (r->>'last_played_at')::bigint,
      coalesce(r->'payload','{}'::jsonb),
      coalesce((r->>'updated_at')::bigint, (extract(epoch from now())*1000)::bigint),
      (r->>'deleted_at')::bigint,
      nullif(r->>'updated_by','')::uuid
    )
    on conflict (user_id, track_key) do update set
      liked = public.sync_taste.liked or excluded.liked,
      liked_at = greatest(coalesce(public.sync_taste.liked_at,0), coalesce(excluded.liked_at,0)),
      plays = greatest(public.sync_taste.plays, excluded.plays),
      last_played_at = greatest(coalesce(public.sync_taste.last_played_at,0), coalesce(excluded.last_played_at,0)),
      payload = case when excluded.updated_at >= public.sync_taste.updated_at then excluded.payload else public.sync_taste.payload end,
      updated_at = greatest(public.sync_taste.updated_at, excluded.updated_at),
      deleted_at = excluded.deleted_at,
      updated_by = excluded.updated_by;
  end loop;

  return jsonb_build_object('ok', true);
end;
$$;


-- Listen Along (ephemeral session state; host updates, guests poll)
create table if not exists public.listen_along_sessions (
  code text primary key,
  host_user_id uuid references auth.users(id) on delete cascade not null,
  track_id text not null default '',
  track_path text not null default '',
  title text not null default '',
  artist text not null default '',
  cover text,
  position double precision not null default 0,
  playing boolean not null default false,
  updated_at bigint not null default (extract(epoch from now()) * 1000)::bigint,
  expires_at bigint not null default ((extract(epoch from now()) + 3600) * 1000)::bigint
);

alter table public.listen_along_sessions enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname='public' and tablename='listen_along_sessions' and policyname='listen_along_select') then
    create policy listen_along_select on public.listen_along_sessions for select using (auth.role() = 'authenticated');
  end if;
  if not exists (select 1 from pg_policies where schemaname='public' and tablename='listen_along_sessions' and policyname='listen_along_insert') then
    create policy listen_along_insert on public.listen_along_sessions for insert with check (auth.uid() = host_user_id);
  end if;
  if not exists (select 1 from pg_policies where schemaname='public' and tablename='listen_along_sessions' and policyname='listen_along_update') then
    create policy listen_along_update on public.listen_along_sessions for update using (auth.uid() = host_user_id) with check (auth.uid() = host_user_id);
  end if;
  if not exists (select 1 from pg_policies where schemaname='public' and tablename='listen_along_sessions' and policyname='listen_along_delete') then
    create policy listen_along_delete on public.listen_along_sessions for delete using (auth.uid() = host_user_id);
  end if;
end $$;

create index if not exists idx_listen_along_expires_at on public.listen_along_sessions(expires_at);
