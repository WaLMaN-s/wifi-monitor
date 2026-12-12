use crate::classifier::matcher::{add_builtin_domains, CompactBlocklist, CompactBlocklistBuilder};
use crate::db::{models::BlocklistSource, rules};
use anyhow::Result;
use reqwest::Client;
use sqlx::SqlitePool;
use std::{
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::Duration,
};

pub fn load_lines_file(path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    content
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Parse format hosts (`0.0.0.0 dom`), adblock (`||dom^`), atau domain polos (`dom`)
pub fn parse_blocklist_text(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let no_comment = line.split('#').next().unwrap_or("").trim();
        if no_comment.is_empty() || no_comment.starts_with('!') || no_comment.starts_with('[') {
            continue;
        }

        let candidate = if let Some(rest) = no_comment.strip_prefix("||") {
            rest.split('^').next().unwrap_or("").split('$').next().unwrap_or("")
        } else if no_comment.starts_with("@@") {
            continue;
        } else {
            let parts: Vec<&str> = no_comment.split_whitespace().collect();
            if parts.len() >= 2
                && (parts[0] == "0.0.0.0" || parts[0] == "127.0.0.1" || parts[0] == "::1" || parts[0] == "::")
            {
                parts[1]
            } else if parts.len() == 1 {
                parts[0]
            } else {
                continue;
            }
        };

        let dom = candidate.trim().trim_end_matches('.').to_ascii_lowercase();
        if is_valid_domain_candidate(&dom) {
            out.push(dom);
        }
    }
    out
}

fn is_valid_domain_candidate(d: &str) -> bool {
    if d.len() < 4 || d.len() > 253 || !d.contains('.') {
        return false;
    }
    if matches!(
        d,
        "localhost" | "localhost.localdomain" | "local" | "broadcasthost" | "ip6-localhost"
    ) {
        return false;
    }
    d.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
}

pub fn cache_file_for_source(cache_dir: &Path, source_id: i64) -> PathBuf {
    cache_dir.join(format!("source_{}.txt", source_id))
}

pub async fn download_and_cache_all(
    pool: &SqlitePool,
    cache_dir: &Path,
    timeout_secs: u64,
) -> Result<(usize, usize)> {
    if !cache_dir.exists() {
        fs::create_dir_all(cache_dir)?;
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(timeout_secs.max(10)))
        .user_agent("wifi-monitor-rumah/0.1")
        .build()?;

    let sources = rules::list_blocklist_sources(pool).await?;
    let mut ok_count = 0usize;
    let mut err_count = 0usize;

    for src in sources {
        if src.enabled == 0 {
            continue;
        }
        match download_single(&client, &src, cache_dir).await {
            Ok(domain_count) => {
                ok_count += 1;
                let _ = rules::update_blocklist_result(pool, src.id, Some(domain_count as i64), None).await;
                tracing::info!(source = %src.name, domains = domain_count, "Blocklist diperbarui");
            }
            Err(e) => {
                err_count += 1;
                let msg = format!("{}", e);
                let _ = rules::update_blocklist_result(pool, src.id, None, Some(&msg)).await;
                tracing::warn!(source = %src.name, error = %msg, "Gagal memperbarui blocklist");
            }
        }
    }

    Ok((ok_count, err_count))
}

async fn download_single(
    client: &Client,
    src: &BlocklistSource,
    cache_dir: &Path,
) -> Result<usize> {
    let resp = client.get(&src.url).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("HTTP {}", resp.status());
    }
    let body = resp.text().await?;
    let domains = parse_blocklist_text(&body);
    let count = domains.len();
    let cache_path = cache_file_for_source(cache_dir, src.id);
    fs::write(cache_path, domains.join("\n"))?;
    Ok(count)
}

pub async fn load_compact_blocklist(
    pool: &SqlitePool,
    cache_dir: &Path,
) -> Result<CompactBlocklist> {
    let sources = rules::list_blocklist_sources(pool).await?;
    let est_cap: usize = sources
        .iter()
        .filter(|s| s.enabled == 1)
        .map(|s| s.domain_count.max(0) as usize)
        .sum();
    let mut builder = CompactBlocklistBuilder::with_capacity(est_cap.saturating_add(128));
    add_builtin_domains(&mut builder);

    let mut line = String::with_capacity(256);
    for src in sources {
        if src.enabled == 0 {
            continue;
        }
        let path = cache_file_for_source(cache_dir, src.id);
        let Ok(file) = File::open(&path) else {
            continue;
        };
        let cat_idx = builder.intern_category(&src.category);
        let mut reader = BufReader::with_capacity(64 * 1024, file);
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => builder.insert_raw(&line, cat_idx),
                Err(_) => break,
            }
        }
    }
    Ok(builder.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_blocklist_formats() {
        let sample = "
# comment
127.0.0.1 localhost
0.0.0.0 badsite.example.com # inline comment
||adblock-domain.org^
@@||allowed-exception.org^
plain-judol.xyz
";
        let parsed = parse_blocklist_text(sample);
        assert_eq!(
            parsed,
            vec![
                "badsite.example.com",
                "adblock-domain.org",
                "plain-judol.xyz"
            ]
        );
    }
}
