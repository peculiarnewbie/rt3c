//! The providers and models the picker scenes start from: four providers, one not ready, with
//! favorites, a new model, legacy models, an unavailable model and sub-providers.

use crate::model::*;

pub const CODEX: &str = "codex";
pub const CLAUDE: &str = "claudeAgent";
pub const OPENCODE: &str = "opencode";
pub const CURSOR: &str = "cursor";

fn model(slug: &str, name: &str) -> ProviderModel {
    ProviderModel {
        slug: slug.into(),
        name: name.into(),
        ..ProviderModel::default()
    }
}

fn provider(id: &str, name: &str, models: Vec<ProviderModel>) -> ProviderInstance {
    ProviderInstance {
        id: ProviderInstanceId(id.into()),
        driver: id.into(),
        display_name: name.into(),
        status: ProviderStatus::Ready,
        enabled: true,
        ready: true,
        models,
        ..ProviderInstance::default()
    }
}

/// The model a fixture thread on `driver` runs.
pub fn selection(driver: &str) -> ModelSelection {
    let slug = match driver {
        CLAUDE => "claude-opus-5-5",
        _ => "gpt-5.5",
    };
    ModelSelection {
        provider: ProviderInstanceId(driver.into()),
        model: slug.into(),
    }
}

pub fn providers() -> Vec<ProviderInstance> {
    vec![
        provider(
            CODEX,
            "Codex",
            vec![
                ProviderModel {
                    default: true,
                    favorite: true,
                    ..model("gpt-5.5", "GPT-5.5")
                },
                ProviderModel {
                    is_new: true,
                    short_name: Some("5.6 Sol".into()),
                    ..model("gpt-5.6-sol", "GPT-5.6 Sol")
                },
                ProviderModel {
                    short_name: Some("5.6 Luna".into()),
                    ..model("gpt-5.6-luna", "GPT-5.6 Luna")
                },
                ProviderModel {
                    legacy: true,
                    ..model("gpt-5", "GPT-5")
                },
                ProviderModel {
                    legacy: true,
                    ..model("gpt-4.1", "GPT-4.1")
                },
            ],
        ),
        provider(
            CLAUDE,
            "Claude",
            vec![
                ProviderModel {
                    default: true,
                    favorite: true,
                    short_name: Some("Opus 5.5".into()),
                    ..model("claude-opus-5-5", "Claude Opus 5.5")
                },
                ProviderModel {
                    short_name: Some("Sonnet 5.5".into()),
                    ..model("claude-sonnet-5-5", "Claude Sonnet 5.5")
                },
                ProviderModel {
                    short_name: Some("Haiku 5.5".into()),
                    ..model("claude-haiku-5-5", "Claude Haiku 5.5")
                },
                ProviderModel {
                    unavailable: true,
                    short_name: Some("Fable 5.2".into()),
                    ..model("claude-fable-5-2", "Claude Fable 5.2")
                },
                ProviderModel {
                    legacy: true,
                    short_name: Some("Opus 4.5".into()),
                    ..model("claude-opus-4-5", "Claude Opus 4.5")
                },
            ],
        ),
        ProviderInstance {
            status: ProviderStatus::Warning,
            status_message: Some("OpenCode Go is signed out.".into()),
            ..provider(
                OPENCODE,
                "OpenCode",
                vec![
                    ProviderModel {
                        sub_provider: Some("Moonshot".into()),
                        favorite: true,
                        ..model("moonshot/kimi-k3", "Moonshot: Kimi K3")
                    },
                    ProviderModel {
                        sub_provider: Some("Moonshot".into()),
                        ..model("moonshot/kimi-k2.5", "Kimi K2.5")
                    },
                    ProviderModel {
                        sub_provider: Some("OpenCode Go".into()),
                        is_new: true,
                        ..model("opencode-go/deepseek-v4.1-flash", "DeepSeek V4.1 Flash")
                    },
                ],
            )
        },
        ProviderInstance {
            status: ProviderStatus::Error,
            status_message: Some("Not signed in. Run `cursor-agent login`.".into()),
            ready: false,
            ..provider(CURSOR, "Cursor", vec![model("composer-2", "Composer 2")])
        },
    ]
}
