/*
Copyright (c) 2026 AI Venture Holdings LLC
Licensed under the Business Source License 1.1
You may not use this file except in compliance with the License.
*/
//! CX Terminal: Smart pattern matching for AI commands
//!
//! Detects user intent and maps to CX commands.

/// Result of pattern matching
#[derive(Debug, Clone)]
pub struct PatternMatch {
    pub command: String,
    pub description: String,
    pub confidence: f32,
    pub needs_name: bool,
}

/// Pattern matcher for CX commands
pub struct PatternMatcher {
    patterns: Vec<Pattern>,
}

struct Pattern {
    keywords: Vec<&'static str>,
    command_template: &'static str,
    description: &'static str,
    needs_name: bool,
    priority: u8,
}

impl PatternMatcher {
    pub fn new() -> Self {
        Self {
            patterns: vec![
                // Project creation patterns
                Pattern {
                    keywords: vec!["create", "python", "project"],
                    command_template: "cx new python {name}",
                    description: "Create a Python project",
                    needs_name: true,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["create", "python"],
                    command_template: "cx new python {name}",
                    description: "Create a Python project",
                    needs_name: true,
                    priority: 8,
                },
                Pattern {
                    keywords: vec!["python", "project"],
                    command_template: "cx new python {name}",
                    description: "Create a Python project",
                    needs_name: true,
                    priority: 7,
                },
                Pattern {
                    keywords: vec!["setup", "python"],
                    command_template: "cx new python {name}",
                    description: "Set up a Python project",
                    needs_name: true,
                    priority: 8,
                },
                Pattern {
                    keywords: vec!["create", "react", "app"],
                    command_template: "cx new react {name}",
                    description: "Create a React app",
                    needs_name: true,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["create", "react"],
                    command_template: "cx new react {name}",
                    description: "Create a React app",
                    needs_name: true,
                    priority: 8,
                },
                Pattern {
                    keywords: vec!["react", "app"],
                    command_template: "cx new react {name}",
                    description: "Create a React app",
                    needs_name: true,
                    priority: 7,
                },
                Pattern {
                    keywords: vec!["create", "next", "app"],
                    command_template: "cx new nextjs {name}",
                    description: "Create a Next.js app",
                    needs_name: true,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["nextjs", "project"],
                    command_template: "cx new nextjs {name}",
                    description: "Create a Next.js app",
                    needs_name: true,
                    priority: 8,
                },
                Pattern {
                    keywords: vec!["create", "node", "project"],
                    command_template: "cx new node {name}",
                    description: "Create a Node.js project",
                    needs_name: true,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["node", "project"],
                    command_template: "cx new node {name}",
                    description: "Create a Node.js project",
                    needs_name: true,
                    priority: 7,
                },
                Pattern {
                    keywords: vec!["create", "api", "backend"],
                    command_template: "cx new fastapi {name}",
                    description: "Create a FastAPI backend",
                    needs_name: true,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["fastapi", "project"],
                    command_template: "cx new fastapi {name}",
                    description: "Create a FastAPI project",
                    needs_name: true,
                    priority: 9,
                },
                Pattern {
                    keywords: vec!["create", "api"],
                    command_template: "cx new fastapi {name}",
                    description: "Create an API project",
                    needs_name: true,
                    priority: 7,
                },
                Pattern {
                    keywords: vec!["create", "docker"],
                    command_template: "cx new docker {name}",
                    description: "Create a Docker project",
                    needs_name: true,
                    priority: 9,
                },
                Pattern {
                    keywords: vec!["dockerize"],
                    command_template: "cx new docker {name}",
                    description: "Create Docker configuration",
                    needs_name: true,
                    priority: 8,
                },
                Pattern {
                    keywords: vec!["create", "go", "project"],
                    command_template: "cx new go {name}",
                    description: "Create a Go project",
                    needs_name: true,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["golang", "project"],
                    command_template: "cx new go {name}",
                    description: "Create a Go project",
                    needs_name: true,
                    priority: 8,
                },
                Pattern {
                    keywords: vec!["create", "rust", "project"],
                    command_template: "cx new rust {name}",
                    description: "Create a Rust project",
                    needs_name: true,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["rust", "project"],
                    command_template: "cx new rust {name}",
                    description: "Create a Rust project",
                    needs_name: true,
                    priority: 8,
                },
                // Template listing
                Pattern {
                    keywords: vec!["list", "templates"],
                    command_template: "cx new --list",
                    description: "List available project templates",
                    needs_name: false,
                    priority: 10,
                },
                Pattern {
                    keywords: vec!["what", "templates"],
                    command_template: "cx new --list",
                    description: "Show available templates",
                    needs_name: false,
                    priority: 9,
                },
                Pattern {
                    keywords: vec!["available", "projects"],
                    command_template: "cx new --list",
                    description: "Show available project types",
                    needs_name: false,
                    priority: 8,
                },
            ],
        }
    }

    /// Every command this matcher can suggest, `{name}` left in place.
    #[cfg(test)]
    pub fn command_templates(&self) -> Vec<&'static str> {
        self.patterns.iter().map(|p| p.command_template).collect()
    }

    /// Match a query against known patterns
    pub fn match_query(&self, query: &str) -> Option<PatternMatch> {
        let query_lower = query.to_lowercase();
        let words: Vec<&str> = query_lower.split_whitespace().collect();

        let mut best_match: Option<(usize, &Pattern, f32)> = None;

        for pattern in &self.patterns {
            let matched_count = pattern
                .keywords
                .iter()
                .filter(|kw| words.iter().any(|w| w.contains(*kw)))
                .count();

            if matched_count == pattern.keywords.len() {
                let confidence = (matched_count as f32 / pattern.keywords.len() as f32)
                    * (pattern.priority as f32 / 10.0);

                if best_match.is_none() || confidence > best_match.as_ref().unwrap().2 {
                    best_match = Some((matched_count, pattern, confidence));
                }
            }
        }

        best_match.map(|(_, pattern, confidence)| PatternMatch {
            command: pattern.command_template.to_string(),
            description: pattern.description.to_string(),
            confidence,
            needs_name: pattern.needs_name,
        })
    }

    /// Extract a potential project name from the query, reduced to characters that
    /// are safe in a shell command and accepted by `cx new`.
    pub fn extract_name(&self, query: &str) -> Option<String> {
        self.raw_name(query).and_then(|raw| safe_name(&raw))
    }

    fn raw_name(&self, query: &str) -> Option<String> {
        let words: Vec<&str> = query.split_whitespace().collect();

        // Look for patterns like "called X", "named X", or quoted strings
        for (i, word) in words.iter().enumerate() {
            if (*word == "called" || *word == "named") && i + 1 < words.len() {
                return Some(
                    words[i + 1]
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string(),
                );
            }
        }

        // Look for quoted strings
        if let Some(start) = query.find('"') {
            if let Some(end) = query[start + 1..].find('"') {
                return Some(query[start + 1..start + 1 + end].to_string());
            }
        }

        // Look for last word that looks like a name (not a common word)
        let common_words = [
            "a",
            "an",
            "the",
            "create",
            "make",
            "new",
            "project",
            "app",
            "with",
            "for",
            "my",
            "please",
            "can",
            "you",
            "i",
            "want",
            "need",
            "setup",
            "set",
            "up",
            "build",
            "start",
            "init",
            "initialize",
            // What to build, not what to call it
            "application",
            "service",
            "server",
            "website",
            "api",
            "template",
            "scaffold",
            "python",
            "react",
            "next",
            "nextjs",
            "next.js",
            "node",
            "nodejs",
            "node.js",
            "fastapi",
            "docker",
            "container",
            "go",
            "golang",
            "rust",
        ];

        for word in words.iter().rev() {
            let clean = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
            if !clean.is_empty() && !common_words.contains(&clean.to_lowercase().as_str()) {
                // Check if it looks like a project name
                if clean
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
                {
                    return Some(clean.to_string());
                }
            }
        }

        None
    }
}

/// The name ends up inside a command line the user may run, so anything the shell
/// could interpret becomes `-`.
fn safe_name(raw: &str) -> Option<String> {
    let name: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let name = name.trim_matches(|c| c == '-' || c == '.');
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

impl Default for PatternMatcher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_python_project() {
        let matcher = PatternMatcher::new();
        let result = matcher.match_query("create a python project");
        assert!(result.is_some());
        assert!(result.unwrap().command.contains("cx new python"));
    }

    #[test]
    fn test_react_app() {
        let matcher = PatternMatcher::new();
        let result = matcher.match_query("create a react app");
        assert!(result.is_some());
        assert!(result.unwrap().command.contains("cx new react"));
    }

    /// Snapshots are not implemented, so nothing may suggest them, and questions
    /// that mention backups must reach the AI instead.
    #[test]
    fn snapshot_requests_are_not_mapped_to_missing_commands() {
        let matcher = PatternMatcher::new();
        for query in ["save my work", "list snapshots", "backup my database"] {
            assert!(matcher.match_query(query).is_none(), "{}", query);
        }
    }

    #[test]
    fn suggested_templates_exist() {
        for command in PatternMatcher::new().command_templates() {
            let template = command.split_whitespace().nth(2).unwrap();
            assert!(
                template == "--list" || crate::cli::new::template_exists(template),
                "{}",
                command
            );
        }
    }

    #[test]
    fn extracted_names_cannot_carry_shell_syntax() {
        let matcher = PatternMatcher::new();
        assert_eq!(
            matcher.extract_name("create a python project \"a; $(touch x)\""),
            Some("a----touch-x".to_string())
        );
        assert_eq!(
            matcher.extract_name("create a python project called `;`"),
            None
        );
        // The template is not the project's name.
        assert_eq!(matcher.extract_name("create a python project"), None);
    }

    #[test]
    fn test_extract_name() {
        let matcher = PatternMatcher::new();
        assert_eq!(
            matcher.extract_name("create a python project called my-app"),
            Some("my-app".to_string())
        );
        assert_eq!(
            matcher.extract_name("create react app \"my-frontend\""),
            Some("my-frontend".to_string())
        );
    }
}
