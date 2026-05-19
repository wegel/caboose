//! Terminal output formatting for review findings.

use crate::colors;
use crate::consolidate::Finding;
use crate::context::GitContext;

// --- Severity ordering ---

const SEVERITY_ORDER: &[&str] = &["Critical", "High", "Med", "Low", "Nit"];

// --- Public API ---

/// Print the consolidated review to stdout, grouped by severity.
pub fn print_review(findings: &[Finding], ctx: &GitContext) {
    eprintln!();
    print_header(findings, ctx);

    if findings.is_empty() {
        println!();
        println!("  {}", colors::ok("✓ No issues found. Looks good!"));
        println!();
        return;
    }

    let mut total = 0;
    for severity in SEVERITY_ORDER {
        total += print_severity_group(findings, severity);
    }
    total += print_unrecognized(findings);

    print_summary(findings, total);
}

// --- Private helpers ---

fn print_header(findings: &[Finding], ctx: &GitContext) {
    let branch = colors::bold(&ctx.branch_name);
    let base = colors::dim(&ctx.base_branch);
    let count = findings.len();
    let label = if count == 0 {
        colors::ok("clean")
    } else {
        colors::warn(&format!(
            "{count} finding{}",
            if count == 1 { "" } else { "s" }
        ))
    };

    println!();
    println!(
        "  {}  {} → {}  ·  {}",
        colors::bold("Review"),
        base,
        branch,
        label
    );
    println!("  {}", colors::dim(&"─".repeat(56)));
}

fn print_severity_group(findings: &[Finding], severity: &str) -> usize {
    let matches: Vec<_> = findings
        .iter()
        .filter(|f| f.severity.eq_ignore_ascii_case(severity))
        .collect();
    if matches.is_empty() {
        return 0;
    }

    println!();
    let icon = colors::severity_icon(severity);
    println!("  {} {}", icon, colors::pill(severity, severity));
    println!();

    for f in &matches {
        let location = format_location(f);
        println!("    {}  {}", colors::path(&location), colors::dim("─"));
        println!("    {}", f.message);
        println!();
    }

    matches.len()
}

fn print_unrecognized(findings: &[Finding]) -> usize {
    let other: Vec<_> = findings
        .iter()
        .filter(|f| {
            !SEVERITY_ORDER
                .iter()
                .any(|s| f.severity.eq_ignore_ascii_case(s))
        })
        .collect();
    if other.is_empty() {
        return 0;
    }

    println!();
    println!("  ? {}", colors::pill("Other", "other"));
    println!();

    for f in &other {
        let location = format_location(f);
        println!("    {}  {}", colors::path(&location), colors::dim("─"));
        println!(
            "    {} {}",
            colors::dim(&format!("[{}]", f.severity)),
            f.message
        );
        println!();
    }

    other.len()
}

fn print_summary(findings: &[Finding], total: usize) {
    println!("  {}", colors::dim(&"─".repeat(56)));

    let mut parts: Vec<String> = vec![format!(
        "{total} finding{}",
        if total == 1 { "" } else { "s" }
    )];
    for severity in SEVERITY_ORDER {
        let count = findings
            .iter()
            .filter(|f| f.severity.eq_ignore_ascii_case(severity))
            .count();
        if count > 0 {
            let icon = colors::severity_icon(severity);
            let label = severity.to_lowercase();
            parts.push(format!("{icon} {count} {label}"));
        }
    }

    println!("  {}", colors::dim(&parts.join("  ·  ")));
    println!();
}

fn format_location(f: &Finding) -> String {
    match f.line {
        Some(line) => format!("{}:{line}", f.file),
        None => f.file.clone(),
    }
}
