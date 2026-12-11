use crate::db::models::DomainRule;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassificationResult {
    pub category: String,
    pub source: String, // "whitelist" | "manual" | "blocklist" | "keyword" | "none"
}

#[derive(Debug, Default)]
pub struct Classifier {
    pub whitelist: HashSet<String>,
    /// domain/suffix -> (category, priority)
    pub manual_rules: HashMap<String, String>,
    /// domain/suffix -> category
    pub blocklist_domains: HashMap<String, String>,
    /// (keyword, category)
    pub porn_keywords: Vec<String>,
    pub judol_keywords: Vec<String>,
}

const BUILTIN_SOSMED: &[&str] = &[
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

const BUILTIN_GAME: &[&str] = &[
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

const BUILTIN_STREAMING: &[&str] = &[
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

impl Classifier {
    pub fn build(
        file_whitelist: Vec<String>,
        porn_keywords: Vec<String>,
        judol_keywords: Vec<String>,
        db_rules: &[DomainRule],
        blocklist_entries: Vec<(String, String)>,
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

        let mut blocklist_domains: HashMap<String, String> = HashMap::new();
        for d in BUILTIN_SOSMED {
            blocklist_domains.insert((*d).to_string(), "sosmed".to_string());
        }
        for d in BUILTIN_GAME {
            blocklist_domains.insert((*d).to_string(), "game".to_string());
        }
        for d in BUILTIN_STREAMING {
            blocklist_domains.insert((*d).to_string(), "streaming".to_string());
        }

        for (domain, cat) in blocklist_entries {
            let dom = normalize_domain(&domain);
            if dom.is_empty() {
                continue;
            }
            match blocklist_domains.get(&dom) {
                Some(existing) if category_priority(existing) >= category_priority(&cat) => {}
                _ => {
                    blocklist_domains.insert(dom, cat);
                }
            }
        }

        Self {
            whitelist,
            manual_rules,
            blocklist_domains,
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
                source: "whitelist".to_string(),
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
        if let Some(cat) = self.lookup_domain_map(&domain, &self.blocklist_domains) {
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
            self.blocklist_domains.len(),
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
            vec![("badporn.com".to_string(), "pornografi".to_string())],
        );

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
                source: "whitelist".to_string(),
            }
        );
        assert!(clf.is_whitelisted("pornhub-mirror-safe.org"));
        assert!(clf.is_whitelisted("cdn.sub.safe-example.com."));
        assert!(!clf.is_whitelisted("badporn.com"));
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
