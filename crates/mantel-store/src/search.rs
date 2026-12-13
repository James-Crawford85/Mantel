//! Full-text search (design §20, plan task 1.13).

use mantel_core::Id;
use serde::Serialize;

use crate::{Campaign, Result, StoreError};

/// Marks around matched words in [`SearchHit::snippet`]. Control characters,
/// so they can't clash with anything a user types.
pub const MATCH_START: char = '\u{2}';
pub const MATCH_END: char = '\u{3}';

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchHit {
    pub id: Id,
    pub kind: String,
    pub name: String,
    pub summary: String,
    /// A piece of the text around the match, with matches marked; empty when
    /// only the name or summary matched.
    pub snippet: String,
}

/// Turn what the user typed into an FTS5 query: every word must match, as a
/// prefix ("grey wat" finds Greywatch). Quotes and operators are taken
/// literally, so no input is a syntax error.
pub fn fts_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

impl Campaign {
    /// Entities matching `text`, best first: name matches rank above alias,
    /// summary and text matches. `kind` limits the search to one kind.
    pub fn search(&self, text: &str, kind: Option<&str>, limit: usize) -> Result<Vec<SearchHit>> {
        let Some(q) = fts_query(text) else {
            return Ok(Vec::new());
        };
        let mut st = self.conn.prepare_cached(
            "SELECT e.id, e.kind, e.name, e.summary,
                    snippet(search, 3, char(2), char(3), '…', 12)
             FROM search JOIN entities e ON e.rowid = search.rowid
             WHERE search MATCH ?1 AND (?2 IS NULL OR e.kind = ?2)
             ORDER BY bm25(search, 10.0, 8.0, 3.0, 1.0), e.name COLLATE NOCASE
             LIMIT ?3",
        )?;
        let rows = st.query_map(rusqlite::params![q, kind, limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, kind, name, summary, snippet) = row?;
            let id = id
                .parse()
                .map_err(|_| StoreError::Corrupt(format!("bad id {id}")))?;
            // Only keep a snippet that shows a match in the text itself.
            let snippet = if snippet.contains(MATCH_START) {
                snippet
            } else {
                String::new()
            };
            out.push(SearchHit {
                id,
                kind,
                name,
                summary,
                snippet,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_are_prefix_words_and_never_syntax_errors() {
        assert_eq!(fts_query("grey wat").as_deref(), Some("\"grey\"* \"wat\"*"));
        assert_eq!(
            fts_query("  \"AND OR ( * ").as_deref(),
            Some("\"AND\"* \"OR\"*")
        );
        assert_eq!(fts_query("--- ()"), None);
        assert_eq!(fts_query("Rovagug's").as_deref(), Some("\"Rovagug's\"*"));
    }
}
