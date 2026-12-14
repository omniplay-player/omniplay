//! catalog: print Netflix home rows, details, seasons and episodes, search results (B1).
//! Plain text on stdout. Each request prints one `[catalog] <name> <ms> ms` line (Q8).
//! Image URLs are printed without their query string.
//! NFVIEW_INJECT_NET_ERR=<start s>:<duration s>:catalog injects catalog request errors (see `netinject`).
use anyhow::{bail, Result};
use omniplay::catalog::{Catalog, Image, Page, Row, RowId, TitleRef};
use omniplay::msl::{self, Cookies, Site};
use std::time::Instant;

const USAGE: &str = "usage: omniplay catalog home [rows] [per_row] | details <id> | seasons <show_id> \
| episodes <season_id> [from] | search <term> [from] | continue | row <list_id> [from]";

fn timed<T>(name: &str, f: impl FnOnce() -> T) -> T {
    let t0 = Instant::now();
    let r = f();
    println!("[catalog] {name} {} ms", t0.elapsed().as_millis());
    r
}

fn arg<T: std::str::FromStr>(args: &[String], i: usize, default: Option<T>) -> Result<T> {
    match args.get(i) {
        Some(s) => s.parse().map_err(|_| anyhow::anyhow!("bad argument {s:?}\n{USAGE}")),
        None => default.ok_or_else(|| anyhow::anyhow!("{USAGE}")),
    }
}

fn opt(v: Option<u32>, unit: &str) -> String {
    v.map_or("-".into(), |n| format!("{n}{unit}"))
}

fn img(i: &Option<Image>) -> &str {
    i.as_ref().map_or("-", Image::display_url)
}

fn title_line(t: &TitleRef) -> String {
    format!(
        "{} {} {} | runtime {} | bookmark {} | poster {}",
        t.id,
        t.kind.name(),
        t.title,
        opt(t.runtime_s, "s"),
        opt(t.bookmark_s, "s"),
        img(&t.poster)
    )
}

fn print_row(r: &Row) {
    println!("#{} [{}] {} (length {}, list {})", r.rank, r.context, r.name, r.length, r.id.list_id);
    for t in &r.items {
        println!("  {}", title_line(t));
    }
}

fn print_page(p: &Page<TitleRef>) {
    for t in &p.items {
        println!("  {}", title_line(t));
    }
    println!("next: {}", p.next.map_or("-".into(), |n| n.to_string()));
}

pub fn run(args: &[String]) -> Result<()> {
    let Some(sub) = args.first().map(String::as_str) else { bail!("{USAGE}") };
    omniplay::netinject::init();
    let cookies = Cookies::load()?;
    let site = timed("site", || Site::fetch(&cookies))?;
    if site.ads_plan {
        eprintln!("warning: this account is on an ads plan; ads are not supported");
    }
    let cat = Catalog::new(cookies, msl::shared(site));
    match sub {
        "home" => {
            let (rows, per_row) = (arg(args, 1, Some(10))?, arg(args, 2, Some(10))?);
            let h = timed("home", || cat.home(rows, per_row))?;
            println!("generation {}, {} rows", h.generation, h.rows.len());
            h.rows.iter().for_each(print_row);
        }
        "details" => {
            let id: u64 = arg(args, 1, None)?;
            let d = timed("details", || cat.details(id))?;
            println!("{} {} {}", d.id, d.kind.name(), d.title);
            println!("year {} | maturity {} | runtime {}", opt(d.year.map(u32::from), ""), d.maturity.as_deref().unwrap_or("-"), opt(d.runtime_s, "s"));
            println!("seasons {} | episodes {}", opt(d.season_count, ""), opt(d.episode_count, ""));
            println!("bookmark {} | credits {}", opt(d.bookmark_s, "s"), opt(d.credits_offset_s, "s"));
            println!("backdrop {}", img(&d.backdrop));
            println!("synopsis {}", d.synopsis);
        }
        "seasons" => {
            let id: u64 = arg(args, 1, None)?;
            let s = timed("seasons", || cat.seasons(id))?;
            println!("{} seasons", s.len());
            for s in s {
                println!("  {} season {} \"{}\" episodes {}", s.id, s.number, s.short_name, s.episode_count);
            }
        }
        "episodes" => {
            let (id, from): (u64, u32) = (arg(args, 1, None)?, arg(args, 2, Some(0))?);
            let p = timed("episodes", || cat.episodes(id, from))?;
            for e in &p.items {
                println!(
                    "  {} S{}E{} {} | runtime {} | bookmark {} | still {}",
                    e.id, e.season, e.number, e.title, opt(e.runtime_s, "s"), opt(e.bookmark_s, "s"), img(&e.still)
                );
            }
            println!("next: {}", p.next.map_or("-".into(), |n| n.to_string()));
        }
        "search" => {
            let term: String = arg(args, 1, None)?;
            let from: u32 = arg(args, 2, Some(0))?;
            let p = timed("search", || cat.search(&term, from))?;
            if p.items.is_empty() {
                println!("no results");
            }
            print_page(&p);
        }
        "continue" => match timed("continue", || cat.continue_watching())? {
            Some(r) => print_row(&r),
            None => println!("no continueWatching row"),
        },
        "row" => {
            // A list id from an earlier `home` (Q13). This process has no home yet: generation 0.
            let list_id: String = arg(args, 1, None)?;
            let from: u32 = arg(args, 2, Some(0))?;
            let p = timed("row", || cat.row(&RowId { generation: 0, list_id }, from))?;
            print_page(&p);
        }
        _ => bail!("{USAGE}"),
    }
    Ok(())
}
