use crate::db::models::DomainRule;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassificationResult {
    pub category: String,
    pub source: String, // "manual" | "blocklist" | "keyword" | "none"
}

/// Compact blocklist index:
/// - `hashes`: sorted 64-bit FNV-1a domain hashes (8 bytes/entry)
/// - `meta`: parallel `(tag24 << 8) | cat_idx` (4 bytes/entry)
/// Total ~12 bytes per domain (vs ~190 bytes for `HashMap<String, String>`),
/// with 88 bits of combined hash to keep collision probability negligible.
#[derive(Debug, Default)]
pub struct CompactBlocklist {
    categories: Vec<String>,
    hashes: Vec<u64>,
    meta: Vec<u32>,
}

#[derive(Debug, Default)]
pub struct CompactBlocklistBuilder {
    categories: Vec<String>,
    cat_to_idx: HashMap<String, u8>,
    entries: Vec<(u64, u32)>,
}

impl CompactBlocklistBuilder {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            categories: Vec::with_capacity(8),
            cat_to_idx: HashMap::with_capacity(8),
            entries: Vec::with_capacity(cap),
        }
    }

    pub fn intern_category(&mut self, cat: &str) -> u8 {
        if let Some(&idx) = self.cat_to_idx.get(cat) {
            return idx;
        }
        let idx = self.categories.len().min(255) as u8;
        if (idx as usize) == self.categories.len() {
            self.categories.push(cat.to_string());
            self.cat_to_idx.insert(cat.to_string(), idx);
        }
        idx
    }

    pub fn insert_normalized(&mut self, domain: &str, cat_idx: u8) {
        if domain.is_empty() {
            return;
        }
        let (h64, tag24) = hash_domain_88(domain);
        let meta = (tag24 << 8) | (cat_idx as u32);
        self.entries.push((h64, meta));
    }

    pub fn insert_raw(&mut self, raw_domain: &str, cat_idx: u8) {
        let trimmed = raw_domain.trim().trim_end_matches('.');
        if trimmed.is_empty() {
            return;
        }
        if trimmed.bytes().all(|b| !b.is_ascii_uppercase()) {
            self.insert_normalized(trimmed, cat_idx);
        } else {
            let lower = trimmed.to_ascii_lowercase();
            self.insert_normalized(&lower, cat_idx);
        }
    }

    pub fn finish(mut self) -> CompactBlocklist {
        let priorities: Vec<u8> = self
            .categories
            .iter()
            .map(|c| category_priority(c))
            .collect();

        // Sort by (h64 ASC, tag24 ASC, category_priority DESC) so dedup keeps highest priority
        self.entries.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| (a.1 >> 8).cmp(&(b.1 >> 8)))
                .then_with(|| {
                    let pa = priorities.get((a.1 & 0xff) as usize).copied().unwrap_or(0);
                    let pb = priorities.get((b.1 & 0xff) as usize).copied().unwrap_or(0);
                    pb.cmp(&pa)
                })
        });
        self.entries
            .dedup_by(|a, b| a.0 == b.0 && (a.1 >> 8) == (b.1 >> 8));

        let len = self.entries.len();
        let mut hashes = Vec::with_capacity(len);
        let mut meta = Vec::with_capacity(len);
        for (h, m) in self.entries {
            hashes.push(h);
            meta.push(m);
        }
        hashes.shrink_to_fit();
        meta.shrink_to_fit();

        CompactBlocklist {
            categories: self.categories,
            hashes,
            meta,
        }
    }
}

impl CompactBlocklist {
    pub fn len(&self) -> usize {
        self.hashes.len()
    }

    pub fn lookup_exact(&self, domain: &str) -> Option<&str> {
        if self.hashes.is_empty() {
            return None;
        }
        let (h64, tag24) = hash_domain_88(domain);
        let mut idx = self.hashes.partition_point(|&h| h < h64);
        while idx < self.hashes.len() && self.hashes[idx] == h64 {
            let m = self.meta[idx];
            if (m >> 8) == tag24 {
                return self.categories.get((m & 0xff) as usize).map(String::as_str);
            }
            idx += 1;
        }
        None
    }

    pub fn lookup_with_parents(&self, domain: &str) -> Option<&str> {
        let mut cur: &str = domain;
        loop {
            if let Some(cat) = self.lookup_exact(cur) {
                return Some(cat);
            }
            match cur.split_once('.') {
                Some((_, rest)) if !rest.is_empty() => cur = rest,
                _ => return None,
            }
        }
    }
}

/// Computes an 88-bit domain fingerprint: (64-bit FNV-1a, 24-bit independent mix).
#[inline]
fn hash_domain_88(domain: &str) -> (u64, u32) {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x9e37_79b9_7f4a_7c15 ^ (domain.len() as u64);
    for &b in domain.as_bytes() {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x0000_0100_0000_01b3);

        h2 = h2.wrapping_mul(0xbf58_476d_1ce4_e5b9).wrapping_add(b as u64);
        h2 ^= h2 >> 31;
    }
    // Final avalanche mix for secondary tag
    h2 ^= h2 >> 30;
    h2 = h2.wrapping_mul(0x94d0_49bb_1331_11eb);
    h2 ^= h2 >> 31;
    let tag24 = (h2 & 0x00ff_ffff) as u32;
    (h1, tag24)
}

#[derive(Debug, Default)]
pub struct Classifier {
    pub whitelist: HashSet<String>,
    /// domain/suffix -> category
    pub manual_rules: HashMap<String, String>,
    /// Compact 88-bit hash index of blocklist + built-in domains
    pub blocklist: CompactBlocklist,
    /// Keyword heuristics
    pub porn_keywords: Vec<String>,
    pub judol_keywords: Vec<String>,
}

pub const BUILTIN_SOSMED: &[&str] = &[
    "facebook.com",
    "fbcdn.net",
    "instagram.com",
    "cdninstagram.com",
    "tiktok.com",
    "tiktokv.com",
    "tiktokcdn.com",
    "musical.ly",
    "twitter.com",
    "x.com",
    "twimg.com",
    "threads.net",
    "snapchat.com",
    "reddit.com",
    "redd.it",
    "pinterest.com",
    "linkedin.com",
    "discord.com",
    "discordapp.com",
];

pub const BUILTIN_GAME: &[&str] = &[
    "roblox.com",
    "rbxcdn.com",
    "mobilelegends.com",
    "moonton.com",
    "garena.com",
    "garena.co.id",
    "freefiremobile.com",
    "pubgmobile.com",
    "steampowered.com",
    "steamcommunity.com",
    "epicgames.com",
    "riotgames.com",
    "valorant.com",
    "hoyoverse.com",
    "mihoyo.com",
    "supercell.com",
    "minecraft.net",
    "xboxlive.com",
    "playstation.net",
    "nintendo.net",
];

pub const BUILTIN_STREAMING: &[&str] = &[
    "youtube.com",
    "youtu.be",
    "googlevideo.com",
    "ytimg.com",
    "netflix.com",
    "nflxvideo.net",
    "nflximg.net",
    "vidio.com",
    "viu.com",
    "hotstar.com",
    "disneyplus.com",
    "wetv.vip",
    "iq.com",
    "twitch.tv",
    "ttvnw.net",
    "spotify.com",
    "scdn.co",
    "joox.com",
    "primevideo.com",
    "visionplus.id",
];

fn category_priority(cat: &str) -> u8 {
    match cat {
        "pornografi" => 6,
        "judi_online" => 5,
        "malware_phishing" => 4,
        "sosmed" => 3,
        "game" => 2,
        "streaming" => 1,
        _ => 0,
    }
}

pub fn normalize_domain(raw: &str) -> String {
    raw.trim().trim_end_matches('.').to_ascii_lowercase()
}

pub fn add_builtin_domains(builder: &mut CompactBlocklistBuilder) {
    let sosmed = builder.intern_category("sosmed");
    for d in BUILTIN_SOSMED {
        builder.insert_normalized(d, sosmed);
    }
    let game = builder.intern_category("game");
    for d in BUILTIN_GAME {
        builder.insert_normalized(d, game);
    }
    let streaming = builder.intern_category("streaming");
    for d in BUILTIN_STREAMING {
        builder.insert_normalized(d, streaming);
    }
}

impl Classifier {
    pub fn build_with_compact(
        file_whitelist: Vec<String>,
        porn_keywords: Vec<String>,
        judol_keywords: Vec<String>,
        db_rules: &[DomainRule],
        blocklist: CompactBlocklist,
    ) -> Self {
        let mut whitelist: HashSet<String> = file_whitelist
            .into_iter()
            .map(|d| normalize_domain(&d))
            .filter(|d| !d.is_empty())
            .collect();

        let mut manual_rules: HashMap<String, String> = HashMap::new();
        for r in db_rules {
            let pat = normalize_domain(&r.pattern);
            if pat.is_empty() {
                continue;
            }
            if r.rule_type == "whitelist" {
                whitelist.insert(pat);
            } else {
                manual_rules.insert(pat, r.category.clone());
            }
        }

        Self {
            whitelist,
            manual_rules,
            blocklist,
            porn_keywords: porn_keywords
                .into_iter()
                .map(|k| k.trim().to_ascii_lowercase())
                .filter(|k| !k.is_empty())
                .collect(),
            judol_keywords: judol_keywords
                .into_iter()
                .map(|k| k.trim().to_ascii_lowercase())
                .filter(|k| !k.is_empty())
                .collect(),
        }
    }

    #[allow(dead_code)]
    pub fn build(
        file_whitelist: Vec<String>,
        porn_keywords: Vec<String>,
        judol_keywords: Vec<String>,
        db_rules: &[DomainRule],
        blocklist_entries: Vec<(String, String)>,
    ) -> Self {
        let mut builder = CompactBlocklistBuilder::with_capacity(blocklist_entries.len() + 64);
        add_builtin_domains(&mut builder);
        for (domain, cat) in blocklist_entries {
            let cat_idx = builder.intern_category(&cat);
            builder.insert_raw(&domain, cat_idx);
        }
        Self::build_with_compact(
            file_whitelist,
            porn_keywords,
            judol_keywords,
            db_rules,
            builder.finish(),
        )
    }

    pub fn classify(&self, raw_domain: &str) -> ClassificationResult {
        let domain = normalize_domain(raw_domain);
        if domain.is_empty() {
            return ClassificationResult {
                category: "lainnya".to_string(),
                source: "none".to_string(),
            };
        }

        // 1. Whitelist (exact or parent domain)
        if self.matches_domain_set(&domain, &self.whitelist) {
            return ClassificationResult {
                category: "lainnya".to_string(),
                source: "manual".to_string(),
            };
        }

        // 2. Manual domain rules (blacklist/custom)
        if let Some(cat) = self.lookup_domain_map(&domain, &self.manual_rules) {
            return ClassificationResult {
                category: cat.to_string(),
                source: "manual".to_string(),
            };
        }

        // 3. Blocklists (downloaded + built-in sosmed/game/streaming)
        if let Some(cat) = self.blocklist.lookup_with_parents(&domain) {
            return ClassificationResult {
                category: cat.to_string(),
                source: "blocklist".to_string(),
            };
        }

        // 4. Keyword heuristic ("dugaan", FR-16) - skip local/reverse DNS
        if !domain.ends_with(".arpa") && !domain.ends_with(".local") && !domain.ends_with(".lan") {
            let host_part = domain.rsplit_once('.').map(|(left, _)| left).unwrap_or(&domain);
            for kw in &self.porn_keywords {
                if host_part.contains(kw.as_str()) {
                    return ClassificationResult {
                        category: "pornografi".to_string(),
                        source: "keyword".to_string(),
                    };
                }
            }
            for kw in &self.judol_keywords {
                if host_part.contains(kw.as_str()) {
                    return ClassificationResult {
                        category: "judi_online".to_string(),
                        source: "keyword".to_string(),
                    };
                }
            }
        }

        ClassificationResult {
            category: "lainnya".to_string(),
            source: "none".to_string(),
        }
    }

    pub fn is_whitelisted(&self, raw_domain: &str) -> bool {
        let domain = normalize_domain(raw_domain);
        !domain.is_empty() && self.matches_domain_set(&domain, &self.whitelist)
    }

    fn matches_domain_set(&self, domain: &str, set: &HashSet<String>) -> bool {
        let mut cur: &str = domain;
        loop {
            if set.contains(cur) {
                return true;
            }
            match cur.split_once('.') {
                Some((_, rest)) if !rest.is_empty() => cur = rest,
                _ => return false,
            }
        }
    }

    fn lookup_domain_map<'a>(
        &self,
        domain: &str,
        map: &'a HashMap<String, String>,
    ) -> Option<&'a str> {
        let mut cur: &str = domain;
        loop {
            if let Some(cat) = map.get(cur) {
                return Some(cat.as_str());
            }
            match cur.split_once('.') {
                Some((_, rest)) if !rest.is_empty() => cur = rest,
                _ => return None,
            }
        }
    }

    pub fn stats(&self) -> (usize, usize, usize, usize) {
        (
            self.whitelist.len(),
            self.manual_rules.len(),
            self.blocklist.len(),
            self.porn_keywords.len() + self.judol_keywords.len(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classification_precedence() {
        let rules = vec![
            DomainRule {
                id: 1,
                pattern: "sub.safe-example.com".to_string(),
                category: "lainnya".to_string(),
                rule_type: "whitelist".to_string(),
                note: None,
                created_at: String::new(),
            },
            DomainRule {
                id: 2,
                pattern: "blocked-custom.net".to_string(),
                category: "judi_online".to_string(),
                rule_type: "blacklist".to_string(),
                note: None,
                created_at: String::new(),
            },
        ];

        let clf = Classifier::build(
            vec!["pornhub-mirror-safe.org".to_string()],
            vec!["pornhub".to_string()],
            vec!["slotgacor".to_string()],
            &rules,
            vec![
                ("badporn.com".to_string(), "sosmed".to_string()),
                ("badporn.com".to_string(), "pornografi".to_string()),
            ],
        );

        // Higher-priority category ("pornografi") must win over "sosmed"
        assert_eq!(
            clf.classify("cdn.badporn.com."),
            ClassificationResult {
                category: "pornografi".to_string(),
                source: "blocklist".to_string(),
            }
        );
        assert_eq!(
            clf.classify("slotgacor88.xyz"),
            ClassificationResult {
                category: "judi_online".to_string(),
                source: "keyword".to_string(),
            }
        );
        assert_eq!(
            clf.classify("pornhub-mirror-safe.org"),
            ClassificationResult {
                category: "lainnya".to_string(),
                source: "manual".to_string(),
            }
        );
        assert_eq!(
            clf.classify("m.youtube.com"),
            ClassificationResult {
                category: "streaming".to_string(),
                source: "blocklist".to_string(),
            }
        );
        assert_eq!(
            clf.classify("play.blocked-custom.net"),
            ClassificationResult {
                category: "judi_online".to_string(),
                source: "manual".to_string(),
            }
        );
    }
}
