//! Likes and playlist editing. Everything here needs the own Spotify sign-in.
use std::cell::RefCell;

use super::*;

const TAG_RUN: u32 = 12;
const TAG_LIKE: u32 = 200;
const TAG_PICK: u32 = 201;
const TAG_NEW_NAME: u32 = 202;
const TAG_CREATE: u32 = 203;
const TAG_RENAME_NAME: u32 = 204;
const TAG_RENAME: u32 = 205;
const TAG_DELETE: u32 = 206;
const TAG_ADD_BASE: u32 = 50_000;
const TAG_REMOVE_BASE: u32 = 60_000;

#[derive(Clone)]
enum Job {
   Like,
   Add(usize),
   Remove(usize),
   Create,
   Rename,
   Delete,
}

#[derive(Default)]
struct Manage {
   me: String,
   track: String,
   liked: Option<bool>,
   slot: Option<Node>,
   body: Option<Node>,
   drawn: String,
   picking: bool,
   open: Option<PlaylistEntry>,
   new_name: String,
   rename: String,
   confirm_delete: bool,
   jobs: Vec<Job>,
}

thread_local! {
   static M: RefCell<Manage> = RefCell::new(Manage::default());
}

fn playlist_id(e: &PlaylistEntry) -> Option<&str> {
   match &e.kind {
      PlaylistKind::Playlist { id, .. } => Some(id),
      PlaylistKind::Liked => None,
   }
}

fn owned(e: &PlaylistEntry) -> bool {
   M.with_borrow(|m| !m.me.is_empty() && m.me == e.owner)
}

fn editable(e: &PlaylistEntry) -> bool {
   playlist_id(e).is_some() && (e.collaborative || owned(e))
}

/// Learns the account id, which tells own playlists from followed ones.
pub(super) async fn load_me() {
   if client_id().is_empty() || M.with_borrow(|m| !m.me.is_empty()) {
      return;
   }
   if let Ok(data) = library_get("/me").await
      && let Some(id) = data.get("id").and_then(|v| v.text())
   {
      M.with_borrow_mut(|m| m.me = id);
   }
}

pub(super) fn forget() {
   M.with_borrow_mut(|m| {
      m.me.clear();
      m.track.clear();
      m.liked = None;
      m.open = None;
      m.picking = false;
   });
}

pub(super) fn opened(entry: &PlaylistEntry) {
   M.with_borrow_mut(|m| {
      m.open = Some(entry.clone());
      m.rename = entry.name.clone();
      m.confirm_delete = false;
   });
}

async fn write(method: HttpMethod, path: &str, body: Option<String>) -> Result<Option<JsonValue>, String> {
   for attempt in 0..2 {
      let token = own_token(attempt > 0).await?;
      let mut headers = vec![("Authorization".to_owned(), format!("Bearer {token}"))];
      if body.is_some() {
         headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
      }
      let res = http_fetch(HttpRequest {
         method,
         url: format!("{SPOTIFY_API}{path}"),
         headers,
         body: Some(body.clone().unwrap_or_default().into_bytes()),
      })
      .await
      .map_err(|e| format!("http error: {e:?}"))?;
      let json = std::str::from_utf8(&res.body).ok().and_then(JsonValue::parse);
      match res.status {
         200..=299 => return Ok(json),
         401 if attempt == 0 => continue,
         403 => {
            return Err(
               "Spotify refused. Disconnect and connect Spotify again to grant editing access"
                  .to_owned(),
            );
         },
         status => return Err(explain_status(status, json.as_ref())),
      }
   }
   Err("Spotify rejected the token".to_owned())
}

fn button(tag: u32, label: &str, active: bool) -> Option<Node> {
   let style = if active { ButtonStyle::Primary } else { ButtonStyle::Ghost };
   small_button(tag, label, style).ok()
}

fn row() -> Option<Node> {
   Node::create(TAG_STATIC, &Component::Row(stack(Space::Xs, Align::Center))).ok()
}

fn name_input(tag: u32, value: String, placeholder: &str) -> Option<Node> {
   Node::create(
      tag,
      &Component::Input(Input {
         initial: value,
         placeholder: placeholder.to_owned(),
         style: InputStyle::Plain,
         multiline: false,
      }),
   )
   .ok()
}

/// Reserves the place under the player for the like and add buttons.
pub(super) fn attach_player(col: &Node) {
   let slot = Node::create(TAG_STATIC, &Component::Column(stack(Space::Xs, Align::Center))).ok();
   if let Some(slot) = &slot {
      col.insert(slot, None);
   }
   M.with_borrow_mut(|m| {
      m.slot = slot;
      m.body = None;
      m.drawn.clear();
   });
}

fn draw_player() {
   let lists: Vec<(usize, String)> = STATE.with_borrow(|s| {
      s.lists
         .iter()
         .enumerate()
         .filter(|(_, e)| editable(e))
         .map(|(i, e)| (i, truncate(&e.name, 30)))
         .collect()
   });
   M.with_borrow_mut(|m| {
      let key = format!("{}{:?}{}{}", m.track, m.liked, m.picking, lists.len());
      if m.drawn == key {
         return;
      }
      let Some(slot) = &m.slot else { return };
      if let Some(old) = m.body.take() {
         slot.remove(&old);
      }
      m.drawn = key;
      let Some(liked) = m.liked else { return };
      let Ok(body) = Node::create(TAG_STATIC, &Component::Column(stack(Space::Xs, Align::Center)))
      else {
         return;
      };
      if let Some(r) = row() {
         if let Some(b) = button(TAG_LIKE, if liked { "♥ Liked" } else { "♡ Like" }, liked) {
            r.insert(&b, None);
         }
         if let Some(b) = button(TAG_PICK, "+ Playlist", m.picking) {
            r.insert(&b, None);
         }
         body.insert(&r, None);
      }
      if m.picking {
         for (i, name) in &lists {
            if let Some(b) = button(TAG_ADD_BASE + *i as u32, name, false) {
               body.insert(&b, None);
            }
         }
         if lists.is_empty()
            && let Ok(n) = txt("No playlists you can edit".to_owned(), TextStyle::Muted, None)
         {
            body.insert(&n, None);
         }
      }
      slot.insert(&body, None);
      m.body = Some(body);
   });
}

/// Runs from the poll loop: checks whether a new track is already liked.
pub(super) async fn tick() {
   let uri = STATE.with_borrow(|s| {
      s.player
         .as_ref()
         .map(|p| p.uri.clone())
         .filter(|u| u.starts_with("spotify:track:"))
         .unwrap_or_default()
   });
   let changed = !client_id().is_empty()
      && M.with_borrow_mut(|m| {
         let changed = m.track != uri;
         if changed {
            m.track = uri.clone();
            m.liked = None;
         }
         changed
      });
   if changed && !uri.is_empty() && stored_refresh().await.is_some() {
      let path = format!("/me/library/contains?uris={}", url_encode(&uri));
      if let Ok(data) = library_get(&path).await {
         let liked = data.items().first().and_then(|v| v.boolean());
         M.with_borrow_mut(|m| {
            if m.track == uri {
               m.liked = liked;
            }
         });
      }
   }
   draw_player();
}

/// "New playlist" row of the list view.
pub(super) fn add_create_row(col: &Node) {
   if client_id().is_empty() || !STATE.with_borrow(|s| s.signed_in) {
      return;
   }
   let name = M.with_borrow(|m| m.new_name.clone());
   let Some(r) = row() else { return };
   if let Some(i) = name_input(TAG_NEW_NAME, name, "New playlist name") {
      r.insert(&i, None);
   }
   if let Some(b) = button(TAG_CREATE, "Create", false) {
      r.insert(&b, None);
   }
   col.insert(&r, None);
}

/// Rename and delete, for a playlist of one's own.
pub(super) fn add_edit_row(col: &Node) {
   let (entry, name, confirm) =
      M.with_borrow(|m| (m.open.clone(), m.rename.clone(), m.confirm_delete));
   let Some(entry) = entry else { return };
   if playlist_id(&entry).is_none() || !owned(&entry) {
      return;
   }
   let Some(r) = row() else { return };
   if let Some(i) = name_input(TAG_RENAME_NAME, name, "Playlist name") {
      r.insert(&i, None);
   }
   if let Some(b) = button(TAG_RENAME, "Rename", false) {
      r.insert(&b, None);
   }
   if let Some(b) = button(TAG_DELETE, if confirm { "Confirm delete" } else { "Delete" }, confirm) {
      r.insert(&b, None);
   }
   col.insert(&r, None);
}

pub(super) fn add_remove_button(track_row: &Node, index: usize) {
   let removable = !client_id().is_empty()
      && M.with_borrow(|m| m.open.clone())
         .is_some_and(|e| matches!(e.kind, PlaylistKind::Liked) || editable(&e));
   if removable && let Some(b) = button(TAG_REMOVE_BASE + index as u32, "✕", false) {
      track_row.insert(&b, None);
   }
}

fn push(job: Job) {
   M.with_borrow_mut(|m| m.jobs.push(job));
   defer(TAG_RUN, 0);
}

fn redraw() {
   STATE.with_borrow_mut(|s| {
      s.lists_ver += 1;
      s.tracks_ver += 1;
   });
   render_panel(false);
}

/// Handles this module's events. Returns false for any other event.
pub(super) fn ui_event(tag: u32, event: &Event) -> bool {
   match (tag, event) {
      (TAG_NEW_NAME, Event::Input(v)) => M.with_borrow_mut(|m| m.new_name = v.clone()),
      (TAG_NEW_NAME, Event::Submit(v)) => {
         M.with_borrow_mut(|m| m.new_name = v.clone());
         push(Job::Create);
      },
      (TAG_RENAME_NAME, Event::Input(v)) => M.with_borrow_mut(|m| m.rename = v.clone()),
      (TAG_RENAME_NAME, Event::Submit(v)) => {
         M.with_borrow_mut(|m| m.rename = v.clone());
         push(Job::Rename);
      },
      (TAG_LIKE, Event::Press) => push(Job::Like),
      (TAG_CREATE, Event::Press) => push(Job::Create),
      (TAG_RENAME, Event::Press) => push(Job::Rename),
      (TAG_DELETE, Event::Press) => {
         let confirmed = M.with_borrow_mut(|m| std::mem::replace(&mut m.confirm_delete, true));
         if confirmed {
            push(Job::Delete);
         } else {
            redraw();
         }
      },
      (TAG_PICK, Event::Press) => {
         M.with_borrow_mut(|m| m.picking = !m.picking);
         draw_player();
         if STATE.with_borrow(|s| !s.lists_loaded && !s.lists_loading) {
            defer(TAG_LOAD_LISTS, 0);
         }
      },
      (t, Event::Press) if (TAG_ADD_BASE..TAG_REMOVE_BASE).contains(&t) => {
         push(Job::Add((t - TAG_ADD_BASE) as usize));
      },
      (t, Event::Press) if t >= TAG_REMOVE_BASE => {
         push(Job::Remove((t - TAG_REMOVE_BASE) as usize));
      },
      _ => return false,
   }
   true
}

async fn like(uri: &str, liked: bool) -> Result<(), String> {
   let method = if liked { HttpMethod::Put } else { HttpMethod::Delete };
   write(method, &format!("/me/library?uris={}", url_encode(uri)), None).await?;
   M.with_borrow_mut(|m| {
      if m.track == uri {
         m.liked = Some(liked);
      }
   });
   Ok(())
}

async fn run_job(job: Job) -> Result<(), String> {
   match job {
      Job::Like => {
         let (uri, liked) = M.with_borrow(|m| (m.track.clone(), m.liked));
         let Some(liked) = liked else { return Ok(()) };
         like(&uri, !liked).await?;
         draw_player();
      },
      Job::Add(i) => {
         let uri = M.with_borrow(|m| m.track.clone());
         let entry = STATE.with_borrow(|s| s.lists.get(i).cloned());
         let Some((entry, id)) = entry.as_ref().and_then(|e| Some((e, playlist_id(e)?))) else {
            return Ok(());
         };
         if uri.is_empty() {
            return Ok(());
         }
         let body = format!("{{\"uris\":[{}]}}", json_escape(&uri));
         write(HttpMethod::Post, &format!("/playlists/{id}/items"), Some(body)).await?;
         toast(&format!("Added to {}", entry.name));
         M.with_borrow_mut(|m| m.picking = false);
         STATE.with_borrow_mut(|s| {
            if let Some(e) = s.lists.get_mut(i) {
               e.total += 1;
            }
         });
         draw_player();
         redraw();
      },
      Job::Remove(i) => {
         let entry = M.with_borrow(|m| m.open.clone());
         let uri = STATE.with_borrow(|s| s.tracks.get(i).map(|t| t.uri.clone()));
         let (Some(entry), Some(uri)) = (entry, uri) else { return Ok(()) };
         match playlist_id(&entry) {
            None => like(&uri, false).await?,
            Some(id) => {
               let body = format!("{{\"items\":[{{\"uri\":{}}}]}}", json_escape(&uri));
               write(HttpMethod::Delete, &format!("/playlists/{id}/items"), Some(body)).await?;
            },
         }
         STATE.with_borrow_mut(|s| s.tracks.retain(|t| t.uri != uri));
         redraw();
      },
      Job::Create => {
         let name = M.with_borrow(|m| m.new_name.trim().to_owned());
         if name.is_empty() {
            return Err("Type a playlist name first".to_owned());
         }
         let body = format!("{{\"name\":{},\"public\":false}}", json_escape(&name));
         write(HttpMethod::Post, "/me/playlists", Some(body)).await?;
         M.with_borrow_mut(|m| m.new_name.clear());
         toast(&format!("Created {name}"));
         load_playlists().await;
      },
      Job::Rename => {
         let (entry, name) = M.with_borrow(|m| (m.open.clone(), m.rename.trim().to_owned()));
         let Some(id) = entry.as_ref().and_then(playlist_id) else { return Ok(()) };
         if name.is_empty() {
            return Err("Type a playlist name first".to_owned());
         }
         let body = format!("{{\"name\":{}}}", json_escape(&name));
         write(HttpMethod::Put, &format!("/playlists/{id}"), Some(body)).await?;
         STATE.with_borrow_mut(|s| s.active_list_name = name.clone());
         toast("Playlist renamed");
         load_playlists().await;
      },
      Job::Delete => {
         let entry = M.with_borrow(|m| m.open.clone());
         let Some(id) = entry.as_ref().and_then(playlist_id) else { return Ok(()) };
         let uri = url_encode(&format!("spotify:playlist:{id}"));
         write(HttpMethod::Delete, &format!("/me/library?uris={uri}"), None).await?;
         M.with_borrow_mut(|m| m.open = None);
         STATE.with_borrow_mut(|s| s.list_view = ListView::Lists);
         toast("Playlist deleted");
         load_playlists().await;
      },
   }
   Ok(())
}

pub(super) async fn run() {
   loop {
      let job = M.with_borrow_mut(|m| (!m.jobs.is_empty()).then(|| m.jobs.remove(0)));
      let Some(job) = job else { break };
      if let Err(err) = run_job(job).await {
         toast(&err);
      }
   }
}

pub(super) const RUN_TAG: u32 = TAG_RUN;
