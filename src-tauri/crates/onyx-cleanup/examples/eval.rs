//! End-to-end check of local cleanup through the same public API the recorder
//! uses: download + verify + unpack the pinned model, warm it, then clean a
//! fixed set of dictations and report each result with its latency.
//!
//! cargo run --release -p onyx-cleanup --example eval -- <models-folder>
//!
//! Exits non-zero if any expectation fails. Never pastes or uploads anything.
use std::time::{Duration, Instant};

struct Case {
    engine: &'static str,
    said: &'static str,
    vocabulary: &'static [&'static str],
    /// Words that must survive, in order.
    keep: &'static [&'static str],
    /// Words (lowercased, without punctuation) that must be gone.
    gone: &'static [&'static str],
}

const CASES: &[Case] = &[
    Case { engine: "cohere", said: "Um, so I think we should, uh, ship it on Friday.", vocabulary: &[],
        keep: &["think", "ship", "Friday"], gone: &["um", "uh"] },
    Case { engine: "cohere", said: "Let's meet at 3, wait no, 4 pm tomorrow.", vocabulary: &[],
        keep: &["meet", "tomorrow"], gone: &[] },
    Case { engine: "cohere", said: "Send the report on Tuesday, no wait, Wednesday.", vocabulary: &[],
        keep: &["Wednesday"], gone: &["tuesday"] },
    Case { engine: "parakeet", said: "um so i was thinking we could uh maybe go tomorrow", vocabulary: &[],
        keep: &["thinking", "maybe", "tomorrow"], gone: &["um", "uh"] },
    Case { engine: "cohere", said: "I I think the the build is broken.", vocabulary: &[],
        keep: &["think", "build", "broken"], gone: &[] },
    Case { engine: "cohere", said: "I like the new design.", vocabulary: &[],
        keep: &["I", "like", "the", "new", "design"], gone: &[] },
    Case { engine: "cohere", said: "I don't know if we should do it.", vocabulary: &[],
        keep: &["don't", "know", "should"], gone: &[] },
    // AGENTS.md regression: ordinary phrases stay separate words, unquoted.
    Case { engine: "cohere", said: "Turn on the quick overlay button.", vocabulary: &[],
        keep: &["quick", "overlay", "button"], gone: &[] },
    Case { engine: "cohere", said: "Um, the kubectl rollout did not finish by 5pm.", vocabulary: &["kubectl"],
        keep: &["kubectl", "not", "5pm"], gone: &["um"] },
    Case { engine: "cohere", said: "No, no, no, that's wrong.", vocabulary: &[],
        keep: &["wrong"], gone: &[] },
    Case { engine: "cohere", said: "Um is a filler word.", vocabulary: &[],
        keep: &["filler", "word"], gone: &[] },
    Case { engine: "cohere", said: "Email it to priya at example dot com please.", vocabulary: &[],
        keep: &["please"], gone: &[] },
    Case { engine: "cohere", said: "We have to, uh, fix the login bug, like, before Friday.", vocabulary: &[],
        keep: &["have", "fix", "login", "Friday"], gone: &["uh"] },
    Case { engine: "cohere", said: "Call Hye-jin about the 2.5 release and keep useState as is.", vocabulary: &["useState"],
        keep: &["Hye-jin", "2.5", "useState"], gone: &[] },
    Case { engine: "cohere", said: "Hola, te digo que no puedo ir.", vocabulary: &[],
        keep: &["no", "puedo"], gone: &[] },
];

/// Known upstream (Hex CleanupTaggerV3.1) behaviour, printed but not failing:
/// "<subject> need/want to, you know|like, <verb>" is read as a false start and
/// the subject phrase is dropped ("We need to, you know, refactor X" ->
/// "Refactor X"). "um"/"uh" in the same place are handled correctly.
const KNOWN_UPSTREAM: &[&str] = &[
    "We need to, you know, refactor the, like, auth module.",
    "I want to, like, try the new build.",
];

const LONG: &str = "Um, okay, so the plan for this week is, uh, pretty simple. First we, we finish the \
    migration of the settings page, and then, you know, we move on to the download flow. I mean the \
    download flow has been, um, kind of flaky on slow networks, so we should add resume support and \
    a checksum. Then on Thursday, no wait, on Friday, we cut the release candidate and send it to the \
    beta group. If anything breaks we, uh, roll back. Oh and, um, don't forget to update the changelog \
    and the README, because the, the install steps changed. Let's also, like, double check the GPU \
    fallback on laptops with integrated graphics, since that has bitten us before. That's basically it.";

fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn main() {
    let folder = std::env::args().nth(1).expect("usage: eval <models-folder>");
    onyx_cleanup::init(folder.into(), true);
    let started = Instant::now();
    onyx_cleanup::install_blocking().expect("install");
    println!("install/verify: {} ms (status {:?})", started.elapsed().as_millis(), onyx_cleanup::status());
    let started = Instant::now();
    onyx_cleanup::prepare_for_capture();
    while !onyx_cleanup::status().loaded && started.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(10));
    }
    println!("load + optimize + warm-up: {} ms", started.elapsed().as_millis());

    // Extra arguments: clean each one and print it (ad-hoc probing).
    let extra: Vec<String> = std::env::args().skip(2).collect();
    if !extra.is_empty() {
        for said in &extra {
            let out = onyx_cleanup::clean(said, "cohere", &[]);
            println!("{:>4} ms {:?}
        -> {:?}", out.latency_ms, said, out.text);
        }
        return;
    }
    let mut failures = 0;
    for case in CASES {
        let vocabulary: Vec<String> = case.vocabulary.iter().map(|s| s.to_string()).collect();
        let out = onyx_cleanup::clean(case.said, case.engine, &vocabulary);
        let words: Vec<String> = out.text.split_whitespace().map(bare).collect();
        let mut problems = Vec::new();
        for keep in case.keep {
            if !words.contains(&bare(keep)) { problems.push(format!("lost {keep:?}")); }
        }
        for gone in case.gone {
            if words.iter().any(|w| w == gone) { problems.push(format!("kept {gone:?}")); }
        }
        if out.text.contains('"') && !case.said.contains('"') { problems.push("added quotes".into()); }
        let english = onyx_cleanup::looks_english(case.said);
        if english && !out.ran { problems.push(format!("did not run: {:?}", out.fallback)); }
        println!("{:>4} ms {} [{}] {:?}\n        -> {:?}", out.latency_ms,
            if problems.is_empty() { "ok  " } else { "FAIL" }, case.engine, case.said, out.text);
        if !problems.is_empty() { println!("        {}", problems.join("; ")); failures += 1; }
    }

    println!("
known upstream behaviour (not counted as failures):");
    for said in KNOWN_UPSTREAM {
        println!("        {:?}
        -> {:?}", said, onyx_cleanup::clean(said, "cohere", &[]).text);
    }

    let mut times = Vec::new();
    let mut long = String::new();
    for _ in 0..10 {
        let t = Instant::now();
        long = onyx_cleanup::clean(LONG, "cohere", &[]).text;
        times.push(t.elapsed().as_millis());
    }
    times.sort();
    println!("\nlong dictation ({} words): p50 {} ms, max {} ms\n  -> {long}",
        LONG.split_whitespace().count(), times[times.len() / 2], times[times.len() - 1]);
    let mut short = Vec::new();
    for _ in 0..50 {
        let t = Instant::now();
        onyx_cleanup::clean("Um, so we, uh, ship it today.", "cohere", &[]);
        short.push(t.elapsed().as_micros());
    }
    short.sort();
    println!("short dictation: p50 {:.1} ms, p95 {:.1} ms", short[25] as f64 / 1000.0, short[47] as f64 / 1000.0);
    if failures > 0 { eprintln!("{failures} case(s) failed"); std::process::exit(1); }
    println!("all {} cases passed", CASES.len());
}
