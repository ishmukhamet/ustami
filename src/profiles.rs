pub fn known_profile(profile: &str) -> bool {
    matches!(profile, "coding" | "confluence" | "message" | "raw")
}

pub fn terms() -> &'static [&'static str] {
    &[
        "OpenCode",
        "Codex",
        "Claude Code",
        "ChatGPT",
        "Confluence",
        "Kubernetes",
        "Docker Compose",
        "Terraform",
        "PostgreSQL",
        "Redis",
        "Kafka",
        "GitHub Actions",
        "TypeScript",
        "Next.js",
        "JSON",
        "YAML",
        "REST API",
        "OpenAPI",
        "GraphQL",
        "gRPC",
    ]
}
