use serde::Serialize;

use crate::presets::{Preset, PresetEffort, PresetModel, PresetTools, WINDOW_MAX, WINDOW_MIN};
use crate::roles::AgentRole;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoleChoice {
    pub id: &'static str,
    pub label: &'static str,
    pub summary: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetChoices {
    pub built_ins: Vec<Preset>,
    pub models: Vec<Choice>,
    pub efforts: Vec<Choice>,
    pub roles: Vec<RoleChoice>,
    pub lean_tools: Vec<&'static str>,
    pub window_min: i64,
    pub window_max: i64,
}

pub const CREATED_BY_YOU: &str = "Criado por você";

pub const fn role_summary(role: AgentRole) -> &'static str {
    match role {
        AgentRole::Lead => "Coordena a equipe e cuida do quadro",
        AgentRole::Builder => "Escreve código e roda testes",
        AgentRole::Reviewer => "Revisa o que os outros fizeram",
        AgentRole::BugHunter => "Caça bugs e reproduz falhas",
        AgentRole::Explorer => "Pesquisa e testa ideias",
        AgentRole::Releaser => "Prepara e publica versões",
    }
}

const fn effort_short(effort: PresetEffort) -> &'static str {
    match effort {
        PresetEffort::Xhigh => "extra",
        other => other.label(),
    }
}

impl PresetChoices {
    pub fn get() -> Self {
        Self {
            built_ins: Preset::built_ins(),
            models: PresetModel::ALL
                .into_iter()
                .map(|m| Choice {
                    id: m.id(),
                    label: m.label(),
                })
                .collect(),
            efforts: PresetEffort::ALL
                .into_iter()
                .map(|e| Choice {
                    id: e.id(),
                    label: effort_short(e),
                })
                .collect(),
            roles: AgentRole::ALL
                .into_iter()
                .map(|r| RoleChoice {
                    id: r.key(),
                    label: r.preset_name(),
                    summary: role_summary(r),
                })
                .collect(),
            lean_tools: PresetTools::LEAN_LIST.to_vec(),
            window_min: WINDOW_MIN,
            window_max: WINDOW_MAX,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_gets_every_choice_the_core_knows() {
        let choices = PresetChoices::get();
        assert_eq!(choices.models.len(), PresetModel::ALL.len());
        assert_eq!(choices.efforts.len(), PresetEffort::ALL.len());
        assert_eq!(choices.roles.len(), AgentRole::ALL.len());
        assert_eq!(choices.lean_tools.len(), PresetTools::LEAN_LIST.len());
        assert_eq!(choices.models[0].id, "claude-opus-5-5");
        assert_eq!(choices.models[0].label, "Opus 5.5");
    }

    #[test]
    fn efforts_use_the_short_words_of_the_swift_picker() {
        let labels: Vec<&str> = PresetChoices::get()
            .efforts
            .iter()
            .map(|e| e.label)
            .collect();
        assert_eq!(labels, ["baixo", "médio", "alto", "extra", "máximo"]);
    }

    #[test]
    fn roles_carry_the_key_of_the_drawings_and_the_swift_summary() {
        let roles = PresetChoices::get().roles;
        let keys: Vec<&str> = roles.iter().map(|r| r.id).collect();
        assert_eq!(
            keys,
            [
                "lead",
                "builder",
                "reviewer",
                "bug-hunter",
                "explorer",
                "releaser"
            ]
        );
        assert_eq!(roles[0].summary, "Coordena a equipe e cuida do quadro");
        assert!(
            roles
                .iter()
                .all(|r| !r.summary.is_empty() && !r.label.is_empty())
        );
    }

    #[test]
    fn it_goes_to_the_screen_in_camel_case() {
        let json = serde_json::to_string(&PresetChoices::get()).unwrap_or_default();
        for key in [
            "\"models\"",
            "\"efforts\"",
            "\"roles\"",
            "\"leanTools\"",
            "\"windowMin\":50000",
            "\"windowMax\":1000000",
            "\"summary\"",
            "\"builtIns\":[{\"builtIn\":true",
        ] {
            assert!(json.contains(key), "{key}");
        }
    }
}
