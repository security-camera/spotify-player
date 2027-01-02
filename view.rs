//! Paged lists and the lyrics view.
use std::cell::RefCell;

use super::*;

const TAG_EXPAND: u32 = 230;
const TAG_TRACKS_UP: u32 = 231;
const TAG_TRACKS_DOWN: u32 = 232;
const TAG_SEARCH_UP: u32 = 233;
const TAG_SEARCH_DOWN: u32 = 234;
const TAG_LINES_UP: u32 = 235;
const TAG_LINES_DOWN: u32 = 236;
const TAG_LINES_FOLLOW: u32 = 237;
const TAG_SEEK_RUN: u32 = 14;
const TAG_LINE_BASE: u32 = 90_000;
pub(super) const RUN_TAG: u32 = TAG_SEEK_RUN;

#[derive(Default)]
struct Pager {
   key: String,
   offset: usize,
}

#[derive(Default)]
struct View {
   expanded: bool,
   tracks: Pager,
   search: Pager,
   /// First line shown after using the arrows. `None` follows the song.
   manual: Option<usize>,
   /// The page now on screen, as first line and one past the last.
   page: (usize, usize),
   song_ver: u64,
}

thread_local! {
   static V: RefCell<View> = RefCell::new(View::default());
}

/// How many list rows fit without scrolling the whole panel.
pub(super) fn page_size(reserved: f64) -> usize {
   let height = Options::load().height.clamp(420.0, 1400.0);
   (((height - reserved) / 52.0) as usize).clamp(3, 20)
}

/// First visible row. Starts over when `key` names another list.
pub(super) fn offset(search: bool, key: &str, len: usize, size: usize) -> usize {
   V.with_borrow_mut(|v| {
      let p = if search { &mut v.search } else { &mut v.tracks };
      if p.key != key {
         p.key = key.to_owned();
         p.offset = 0;
      }
      p.offset = p.offset.min(len.saturating_sub(1) / size * size);
      p.offset
   })
}

/// The arrows above a list, when it does not fit on one page.
pub(super) fn add_arrows(col: &Node, search: bool, offset: usize, len: usize, size: usize) {
   if len <= size {
      return;
   }
   let (up, down) = if search {
      (TAG_SEARCH_UP, TAG_SEARCH_DOWN)
   } else {
      (TAG_TRACKS_UP, TAG_TRACKS_DOWN)
   };
   let Ok(row) = Node::create(TAG_STATIC, &Component::Row(stack(Space::Sm, Align::Center))) else {
      return;
   };
   if let Ok(b) = small_button(up, "▲", ButtonStyle::Secondary) {
      row.insert(&b, None);
   }
   if let Ok(b) = small_button(down, "▼", ButtonStyle::Secondary) {
      row.insert(&b, None);
   }
   let range = format!("{}–{} of {len}", offset + 1, (offset + size).min(len));
   if let Ok(t) = txt(range, TextStyle::Muted, None) {
      row.insert(&t, None);
   }
   col.insert(&row, None);
}

fn line_style(current: bool) -> (TextStyle, Option<u32>) {
   if current {
      (TextStyle::Body, Some(0x1D_B954))
   } else {
      (TextStyle::Muted, None)
   }
}

/// A clickable row. The host wraps its text to the real width of the window,
/// which a plugin cannot know.
fn add_line(col: &Node, index: usize, text: &str, current: bool) {
   let (style, color) = line_style(current);
   let text = if text.trim().is_empty() { "♪" } else { text };
   let Ok(row) = small_button(TAG_LINE_BASE + index as u32, "", ButtonStyle::Ghost) else {
      return;
   };
   if let Ok(body) = Node::create(TAG_STATIC, &Component::Column(stack(Space::None, Align::Stretch)))
      && let Ok(n) = txt(text.to_owned(), style, color)
   {
      body.insert(&n, None);
      row.insert(&body, None);
   }
   col.insert(&row, None);
}

/// Estimated height of each line, and the room for them in the expanded view.
/// Only used to page: the wrapping itself is the host's.
fn measure() -> (Vec<usize>, usize) {
   let opts = Options::load();
   let width = match opts.display_mode {
      DisplayMode::Floating => opts.width.clamp(280.0, 620.0),
      DisplayMode::Dialog => 560.0,
      DisplayMode::Page => 900.0,
   };
   let per_row = (((width - 48.0) / 7.0) as usize).max(20);
   let heights = STATE.with_borrow(|s| {
      s.lyrics_lines
         .iter()
         .map(|l| l.text.chars().count().div_ceil(per_row).max(1) * 19 + 14)
         .collect()
   });
   let height = opts.height.clamp(420.0, 1400.0) as usize;
   (heights, height.saturating_sub(200).max(200))
}

fn page_end(rows: &[usize], budget: usize, start: usize) -> usize {
   let mut used = 0;
   let mut end = start;
   while end < rows.len() && (end == start || used + rows[end] <= budget) {
      used += rows[end];
      end += 1;
   }
   end
}

fn page_start(rows: &[usize], budget: usize, end: usize) -> usize {
   let mut used = 0;
   let mut start = end;
   while start > 0 && used + rows[start - 1] <= budget {
      used += rows[start - 1];
      start -= 1;
   }
   start
}

pub(super) fn render_lyrics(force: bool, lyrics_ver: u64, lyric_idx: Option<usize>) {
   let expanded = V.with_borrow(|v| v.expanded);
   let built = STATE.with_borrow(|s| {
      s.panel
         .as_ref()
         .map(|p| (p.lyrics_body.is_some() && !force, p.built_lyrics_ver, p.built_lyric_idx))
   });
   let Some((exists, built_ver, built_idx)) = built else { return };
   if exists && built_ver == lyrics_ver && built_idx == lyric_idx {
      return;
   }
   let manual = V.with_borrow_mut(|v| {
      if v.song_ver != lyrics_ver {
         v.song_ver = lyrics_ver;
         v.manual = None;
      }
      v.manual
   });

   let Ok(col) = Node::create(TAG_STATIC, &Component::Column(stack(Space::Xs, Align::Stretch)))
   else {
      return;
   };
   if let Ok(head) = Node::create(TAG_STATIC, &Component::Row(stack(Space::Sm, Align::Center))) {
      if let Ok(t) = txt("LYRICS".to_owned(), TextStyle::Label, Some(0x1D_B954)) {
         head.insert(&t, None);
      }
      let label = if expanded { "Collapse" } else { "Expand" };
      if let Ok(b) = small_button(TAG_EXPAND, label, ButtonStyle::Ghost) {
         head.insert(&b, None);
      }
      if expanded {
         for (tag, label) in [(TAG_LINES_UP, "▲"), (TAG_LINES_DOWN, "▼")] {
            if let Ok(b) = small_button(tag, label, ButtonStyle::Secondary) {
               head.insert(&b, None);
            }
         }
         if manual.is_some()
            && let Ok(b) = small_button(TAG_LINES_FOLLOW, "Follow", ButtonStyle::Ghost)
         {
            head.insert(&b, None);
         }
      }
      col.insert(&head, None);
   }

   // Only what fits is drawn, so that nothing here needs its own scrolling.
   let window = if expanded {
      let (rows, budget) = measure();
      let start = manual.unwrap_or_else(|| {
         let current = lyric_idx.unwrap_or(0).min(rows.len());
         let follow = page_start(&rows, budget / 3, current);
         follow.min(page_start(&rows, budget, rows.len()))
      });
      Some((start, page_end(&rows, budget, start)))
   } else {
      None
   };
   if let Some(page) = window {
      V.with_borrow_mut(|v| v.page = page);
   }

   STATE.with_borrow(|s| {
      let note = |value: &str| {
         if let Ok(n) = txt(value.to_owned(), TextStyle::Muted, None) {
            col.insert(&n, None);
         }
      };
      if s.lyrics_loading {
         note("Loading lyrics…");
      } else if s.lyrics_lines.is_empty() {
         note("No synced lyrics found.");
      } else {
         let total = s.lyrics_lines.len();
         let (start, end) = window.unwrap_or_else(|| {
            let end = (lyric_idx.unwrap_or(0).saturating_sub(2) + 5).min(total);
            (end.saturating_sub(5), end)
         });
         for i in start..end.min(total) {
            add_line(&col, i, &s.lyrics_lines[i].text, lyric_idx == Some(i));
         }
      }
   });

   STATE.with_borrow_mut(|s| {
      if let Some(p) = &mut s.panel {
         swap_lyrics(p, col);
         p.built_lyrics_ver = lyrics_ver;
         p.built_lyric_idx = lyric_idx;
      }
   });
}

/// Handles this module's events. Returns false for any other event.
pub(super) fn ui_event(tag: u32, event: &Event) -> bool {
   if matches!(event, Event::Press) && tag >= TAG_LINE_BASE {
      let time = STATE.with_borrow(|s| {
         s.lyrics_lines.get((tag - TAG_LINE_BASE) as usize).map(|l| l.time_ms)
      });
      if let Some(ms) = time {
         V.with_borrow_mut(|v| v.manual = None);
         defer(TAG_SEEK_RUN, ms);
      }
      return true;
   }
   if !matches!(event, Event::Press) || !(TAG_EXPAND..=TAG_LINES_FOLLOW).contains(&tag) {
      return false;
   }
   if tag == TAG_EXPAND || tag >= TAG_LINES_UP {
      let (rows, budget) = measure();
      V.with_borrow_mut(|v| match tag {
         TAG_LINES_UP => v.manual = Some(page_start(&rows, budget, v.page.0)),
         TAG_LINES_DOWN => {
            let next = if v.page.1 < rows.len() { v.page.1 } else { v.page.0 };
            v.manual = Some(next);
         },
         TAG_LINES_FOLLOW => v.manual = None,
         _ => {
            v.expanded = !v.expanded;
            v.manual = None;
         },
      });
      STATE.with_borrow_mut(|s| {
         if let Some(p) = &mut s.panel {
            p.built_lyrics_ver = u64::MAX;
         }
      });
   } else {
      let search = tag >= TAG_SEARCH_UP;
      // The reserved heights match the ones used while drawing.
      let size = page_size(if search { SEARCH_RESERVED } else { TRACKS_RESERVED });
      V.with_borrow_mut(|v| {
         let p = if search { &mut v.search } else { &mut v.tracks };
         p.offset = if tag == TAG_TRACKS_UP || tag == TAG_SEARCH_UP {
            p.offset.saturating_sub(size)
         } else {
            p.offset + size
         };
      });
      STATE.with_borrow_mut(|s| {
         s.tracks_ver += 1;
         s.search_ver += 1;
      });
   }
   render_panel(false);
   true
}

pub(super) const TRACKS_RESERVED: f64 = 300.0;
pub(super) const SEARCH_RESERVED: f64 = 520.0;

/// Jumps the song to the pressed line.
pub(super) async fn seek(ms: u64) {
   match spotify_api(HttpMethod::Put, &format!("/me/player/seek?position_ms={ms}"), None).await {
      Ok((status, data)) if !(200..300).contains(&status) => {
         toast(&explain_status(status, data.as_ref()));
      },
      Err(err) => toast(&err),
      Ok(_) => {
         STATE.with_borrow_mut(|s| {
            if let Some(p) = &mut s.player {
               p.progress_ms = ms;
               p.ts_ms = now();
            }
            s.next_poll_ms = now() + 1_500;
            // Redraw even when the highlighted line stays the same.
            if let Some(panel) = &mut s.panel {
               panel.built_lyrics_ver = u64::MAX;
            }
         });
         render_panel(false);
      },
   }
}
