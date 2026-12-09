use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Default)]
pub struct OuiDatabase {
    entries: HashMap<[u8; 3], String>,
}

impl OuiDatabase {
    pub fn load_default() -> Self {
        let candidates = [
            "/usr/share/ieee-data/oui.txt",
            "/usr/share/misc/oui.txt",
            "/app/config/oui.txt",
        ];
        for path in candidates {
            if Path::new(path).exists() {
                if let Ok(db) = Self::load_from_file(Path::new(path)) {
                    tracing::info!(path = path, entries = db.entries.len(), "Database OUI merek perangkat dimuat");
                    return db;
                }
            }
        }
        tracing::warn!("File oui.txt tidak ditemukan; memakai deteksi merek bawaan + fingerprint DNS");
        Self::default()
    }

    pub fn load_from_file(path: &Path) -> std::io::Result<Self> {
        let content = fs::read_to_string(path)?;
        Ok(Self::parse_oui_text(&content))
    }

    pub fn parse_oui_text(content: &str) -> Self {
        let mut entries = HashMap::new();
        for line in content.lines() {
            // Format IEEE oui.txt: "3C-13-5A   (hex)\t\tXiaomi Communications Co Ltd"
            let Some((left, right)) = line.split_once("(hex)") else {
                continue;
            };
            let prefix = left.trim();
            let org = right.trim();
            if org.is_empty() {
                continue;
            }
            if let Some(octets) = parse_oui_prefix(prefix) {
                entries.insert(octets, org.to_string());
            }
        }
        Self { entries }
    }

    /// Kembalikan (nama_otomatis_ramah, nama_org_resmi) dari MAC address
    pub fn lookup(&self, mac: &str) -> Option<(String, String)> {
        let octets = parse_oui_prefix(mac)?;
        let org = self.entries.get(&octets)?;
        let friendly = friendly_brand_from_org(org);
        Some((friendly, org.clone()))
    }
}

fn parse_oui_prefix(raw: &str) -> Option<[u8; 3]> {
    let hex: String = raw
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(6)
        .collect();
    if hex.len() < 6 {
        return None;
    }
    let b0 = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let b1 = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b2 = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([b0, b1, b2])
}

pub fn friendly_brand_from_org(org: &str) -> String {
    let lower = org.to_ascii_lowercase();
    let mapped = if lower.contains("xiaomi") || lower.contains("redmi") || lower.contains("poco") {
        Some("HP Xiaomi")
    } else if lower.contains("samsung") {
        Some("HP Samsung")
    } else if lower.contains("apple") {
        Some("Perangkat Apple")
    } else if lower.contains("realme") {
        Some("HP Realme")
    } else if lower.contains("oppo") {
        Some("HP OPPO")
    } else if lower.contains("vivo") {
        Some("HP Vivo")
    } else if lower.contains("huawei") {
        Some("HP Huawei")
    } else if lower.contains("honor") {
        Some("HP Honor")
    } else if lower.contains("infinix") {
        Some("HP Infinix")
    } else if lower.contains("tecno") {
        Some("HP Tecno")
    } else if lower.contains("itel") {
        Some("HP itel")
    } else if lower.contains("transsion") {
        Some("HP Infinix/Tecno")
    } else if lower.contains("oneplus") {
        Some("HP OnePlus")
    } else if lower.contains("google") {
        Some("HP Google Pixel")
    } else if lower.contains("motorola") {
        Some("HP Motorola")
    } else if lower.contains("nokia") || lower.contains("hmd global") {
        Some("HP Nokia")
    } else if lower.contains("sony") {
        Some("Perangkat Sony")
    } else if lower.contains("asus") {
        Some("Perangkat ASUS")
    } else if lower.contains("lenovo") {
        Some("Perangkat Lenovo")
    } else if lower.contains("intel") {
        Some("Laptop/PC Intel")
    } else if lower.contains("realtek") {
        Some("Laptop/PC Realtek")
    } else if lower.contains("mediatek") {
        Some("Perangkat MediaTek")
    } else if lower.contains("qualcomm") {
        Some("Perangkat Qualcomm")
    } else if lower.contains("tp-link") {
        Some("Router TP-Link")
    } else if lower.contains("zte") {
        Some("Router ZTE")
    } else if lower.contains("lg innotek") || lower.contains("lg electronics") {
        Some("Perangkat LG")
    } else if lower.contains("dell") {
        Some("Laptop/PC Dell")
    } else if lower.contains("hewlett packard") || lower.contains("hp inc") {
        Some("Laptop/PC HP")
    } else if lower.contains("acer") {
        Some("Laptop/PC Acer")
    } else if lower.contains("raspberry pi") {
        Some("Raspberry Pi")
    } else if lower.contains("espressif") {
        Some("Perangkat IoT (ESP)")
    } else {
        None
    };

    if let Some(brand) = mapped {
        return brand.to_string();
    }

    let cleaned = org
        .split([',', '('])
        .next()
        .unwrap_or(org)
        .trim()
        .trim_end_matches("Co.")
        .trim_end_matches("Ltd.")
        .trim_end_matches("Inc.")
        .trim_end_matches("Corp.")
        .trim();

    if cleaned.is_empty() {
        org.to_string()
    } else {
        cleaned.chars().take(28).collect()
    }
}

/// Deteksi merek HP/OS dari domain cloud/telemetri sistem (berguna juga untuk perangkat dengan MAC acak)
pub fn detect_brand_from_domain(domain: &str) -> Option<&'static str> {
    let d = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let ends = |suffix: &str| d == suffix || d.ends_with(&format!(".{}", suffix));

    if ends("miui.com")
        || ends("xiaomi.com")
        || ends("xiaomi.net")
        || ends("mi.com")
    {
        return Some("HP Xiaomi");
    }
    if ends("samsungcloud.com")
        || ends("samsungapps.com")
        || ends("samsungqbe.com")
        || ends("ospserver.net")
        || ends("samsungdm.com")
    {
        return Some("HP Samsung");
    }
    if ends("heytapmobile.com")
        || ends("heytapdl.com")
        || ends("oppomobile.com")
        || ends("coloros.com")
        || ends("oppo.com")
        || ends("realme.com")
    {
        return Some("HP OPPO/Realme");
    }
    if ends("vivoglobal.com") || ends("vivo.com.cn") || ends("vivo.com") {
        return Some("HP Vivo");
    }
    if ends("captive.apple.com")
        || ends("icloud.com")
        || ends("mesu.apple.com")
        || ends("ess.apple.com")
        || ends("push.apple.com")
    {
        return Some("Perangkat Apple");
    }
    if ends("hicloud.com")
        || ends("dbankcloud.com")
        || ends("huawei.com")
        || ends("hihonor.com")
    {
        return Some("HP Huawei/Honor");
    }
    if ends("infinixmobility.com")
        || ends("transsion.com")
        || ends("shalltry.com")
        || ends("tecno-mobile.com")
    {
        return Some("HP Infinix/Tecno");
    }
    if ends("archlinux.org") {
        return Some("Laptop/PC Arch Linux");
    }
    if ends("msftconnecttest.com")
        || ends("msftncsi.com")
        || ends("windowsupdate.com")
    {
        return Some("Laptop/PC Windows");
    }

    None
}

/// Gabungkan hostname DHCP/AdGuard + merek OUI menjadi nama awal yang jelas
pub fn compose_auto_name(hint_name: Option<&str>, brand: Option<&str>) -> Option<String> {
    let clean_hint = hint_name
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("localhost"));

    match (clean_hint, brand) {
        (Some(h), Some(b)) => {
            let hl = h.to_ascii_lowercase();
            let brand_core = b
                .trim_start_matches("HP ")
                .trim_start_matches("Perangkat ")
                .trim_start_matches("Laptop/PC ")
                .trim_start_matches("Router ")
                .to_ascii_lowercase();
            if hl.contains(&brand_core) {
                Some(h.to_string())
            } else {
                Some(format!("{} ({})", h, b))
            }
        }
        (Some(h), None) => Some(h.to_string()),
        (None, Some(b)) => Some(b.to_string()),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_oui_parse_and_brand_mapping() {
        let sample = "
3C-13-5A   (hex)\t\tXiaomi Communications Co Ltd
34-2E-B7   (hex)\t\tIntel Corporate
00-1A-2B   (hex)\t\tSAMSUNG ELECTRO-MECHANICS(THAILAND)
";
        let db = OuiDatabase::parse_oui_text(sample);
        let (name1, org1) = db.lookup("3c:13:5a:44:7f:91").unwrap();
        assert_eq!(name1, "HP Xiaomi");
        assert!(org1.contains("Xiaomi"));

        let (name2, _) = db.lookup("34:2e:b7:00:13:a6").unwrap();
        assert_eq!(name2, "Laptop/PC Intel");

        let (name3, _) = db.lookup("00:1a:2b:11:22:33").unwrap();
        assert_eq!(name3, "HP Samsung");

        assert_eq!(
            detect_brand_from_domain("api.miui.com"),
            Some("HP Xiaomi")
        );
        assert_eq!(
            detect_brand_from_domain("captive.apple.com"),
            Some("Perangkat Apple")
        );
        assert_eq!(
            compose_auto_name(Some("Galaxy-A54"), Some("HP Samsung")).as_deref(),
            Some("Galaxy-A54 (HP Samsung)")
        );
        assert_eq!(
            compose_auto_name(Some("Redmi-Note-12"), Some("HP Xiaomi")).as_deref(),
            Some("Redmi-Note-12 (HP Xiaomi)")
        );
    }
}
