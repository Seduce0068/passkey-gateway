//! Paths for the AI environment. HOME is the only required input.

use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self, String> {
        let home = env::var_os("HOME").ok_or("HOME is not set")?;
        Ok(Self {
            home: PathBuf::from(home),
        })
    }

    pub fn agents(&self) -> PathBuf {
        self.home.join(".agents")
    }

    pub fn opencode(&self) -> PathBuf {
        self.home.join(".config/opencode")
    }

    #[allow(dead_code)]
    pub fn dsh(&self) -> PathBuf {
        self.home.join(".dsh")
    }

    #[allow(dead_code)]
    pub fn dsh_agentrouter(&self) -> PathBuf {
        self.home.join(".dsh-agentrouter")
    }

    #[allow(dead_code)]
    pub fn out(&self) -> PathBuf {
        self.home.join(".local/share/ai-env-review")
    }

    pub fn out_rs(&self) -> PathBuf {
        self.home.join(".local/share/ai-env-review-rs")
    }

    pub fn skill_paths(&self) -> Vec<PathBuf> {
        vec![
            self.agents().join("skills"),
            self.opencode().join("skills"),
            self.home.join(".claude/skills"),
        ]
    }

    pub fn antigravity_skills(&self) -> PathBuf {
        self.home.join(".gemini/config/skills")
    }

    pub fn project_agents(&self) -> Vec<PathBuf> {
        vec![
            self.home
                .join("ドキュメント/作業用/userscript/userscript/AGENTS.md"),
            self.home
                .join("ドキュメント/作業用/Policy_discussion_casualconversation/AGENTS.md"),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_derive_from_home() {
        let p = Paths {
            home: PathBuf::from("/tmp/home"),
        };
        assert_eq!(p.agents(), PathBuf::from("/tmp/home/.agents"));
        assert_eq!(p.out(), PathBuf::from("/tmp/home/.local/share/ai-env-review"));
        assert_eq!(p.skill_paths().len(), 3);
    }
}
