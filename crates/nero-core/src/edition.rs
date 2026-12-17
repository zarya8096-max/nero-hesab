use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Distinct standalone desktop application edition.
/// Each edition has its own Windows installer, app identifier, icon, SQLite database,
/// strictly-local loopback port, and edition-scoped local MCP server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppEdition {
    Personal,
    Freelance,
    Business,
    Corporate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditionInfo {
    pub edition: AppEdition,
    pub slug: String,
    pub app_name_fa: String,
    pub app_name_en: String,
    pub tagline_fa: String,
    pub default_port: u16,
    pub mcp_server_name: String,
    pub mcp_binary_name: String,
    pub data_dir_name: String,
    pub local_only: bool,
}

impl AppEdition {
    pub fn as_str(&self) -> &'static str {
        match self {
            AppEdition::Personal => "personal",
            AppEdition::Freelance => "freelance",
            AppEdition::Business => "business",
            AppEdition::Corporate => "corporate",
        }
    }

    pub fn from_str_safe(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "personal" | "nero-personal" | "nero_personal" => AppEdition::Personal,
            "business" | "store" | "shop" | "nero-business" | "nero_business" => AppEdition::Business,
            "corporate" | "company" | "enterprise" | "nero-corporate" | "nero_corporate" => AppEdition::Corporate,
            _ => AppEdition::Freelance,
        }
    }

    pub fn from_env_or(default: Self) -> Self {
        if let Ok(v) = std::env::var("NERO_EDITION") {
            if !v.trim().is_empty() {
                return Self::from_str_safe(&v);
            }
        }
        default
    }

    pub fn app_name_fa(&self) -> &'static str {
        match self {
            AppEdition::Personal => "نِرو شخصی",
            AppEdition::Freelance => "نِرو فریلنس",
            AppEdition::Business => "نِرو بیزینس",
            AppEdition::Corporate => "نِرو شرکتی",
        }
    }

    pub fn app_name_en(&self) -> &'static str {
        match self {
            AppEdition::Personal => "Nero Personal",
            AppEdition::Freelance => "Nero Freelance",
            AppEdition::Business => "Nero Business",
            AppEdition::Corporate => "Nero Corporate",
        }
    }

    pub fn tagline_fa(&self) -> &'static str {
        match self {
            AppEdition::Personal => "حسابداری شخصی و خانواده — ساده، دقیق، آفلاین و هوشمند",
            AppEdition::Freelance => "حسابداری حرفه‌ای فریلنسری، پروژه‌ها، دفتر دوطرفه و MCP محلی",
            AppEdition::Business => "حسابداری حرفه‌ای فروشگاه و کسب‌وکار، صندوق POS، انبارداری و سود و زیان",
            AppEdition::Corporate => "حسابداری جامع شرکتی، حقوق و دستمزد، مراکز هزینه، اموال، تنخواه و بستن سال مالی",
        }
    }

    pub fn default_port(&self) -> u16 {
        match self {
            AppEdition::Personal => 4781,
            AppEdition::Freelance => 4780,
            AppEdition::Business => 4782,
            AppEdition::Corporate => 4783,
        }
    }

    pub fn data_dir_name(&self) -> &'static str {
        match self {
            AppEdition::Personal => "NeroPersonal",
            AppEdition::Freelance => "NeroFreelance",
            AppEdition::Business => "NeroBusiness",
            AppEdition::Corporate => "NeroCorporate",
        }
    }

    pub fn db_file_name(&self) -> &'static str {
        match self {
            AppEdition::Personal => "nero_personal.db",
            AppEdition::Freelance => "nero_freelance.db",
            AppEdition::Business => "nero_business.db",
            AppEdition::Corporate => "nero_corporate.db",
        }
    }

    pub fn mcp_server_name(&self) -> &'static str {
        match self {
            AppEdition::Personal => "nero-personal",
            AppEdition::Freelance => "nero-freelance",
            AppEdition::Business => "nero-business",
            AppEdition::Corporate => "nero-corporate",
        }
    }

    pub fn mcp_binary_name(&self) -> &'static str {
        match self {
            AppEdition::Personal => "nero-personal-mcp",
            AppEdition::Freelance => "nero-freelance-mcp",
            AppEdition::Business => "nero-business-mcp",
            AppEdition::Corporate => "nero-corporate-mcp",
        }
    }

    pub fn default_db_path(&self) -> PathBuf {
        let edition_env = match self {
            AppEdition::Personal => "NERO_PERSONAL_DB",
            AppEdition::Freelance => "NERO_FREELANCE_DB",
            AppEdition::Business => "NERO_BUSINESS_DB",
            AppEdition::Corporate => "NERO_CORPORATE_DB",
        };
        for var in [edition_env, "NERO_DB_PATH", "NERO_HESAB_DB"] {
            if let Ok(env_path) = std::env::var(var) {
                if !env_path.trim().is_empty() {
                    return PathBuf::from(env_path);
                }
            }
        }
        let base = dirs::data_local_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join(self.data_dir_name()).join(self.db_file_name())
    }

    pub fn info(&self) -> EditionInfo {
        EditionInfo {
            edition: *self,
            slug: self.as_str().to_string(),
            app_name_fa: self.app_name_fa().to_string(),
            app_name_en: self.app_name_en().to_string(),
            tagline_fa: self.tagline_fa().to_string(),
            default_port: self.default_port(),
            mcp_server_name: self.mcp_server_name().to_string(),
            mcp_binary_name: self.mcp_binary_name().to_string(),
            data_dir_name: self.data_dir_name().to_string(),
            local_only: true,
        }
    }
}
