//! The public demo's sample data (`laravel migrate:fresh --seeder=demo`, run by `demo:reset`):
//! the shared demo account, ten authors, 150 posts over the past year, their comments and tags,
//! categories, showcase items and a few notifications. The same rows on every reset: the
//! choices come from a fixed-seed generator, the dates count back from now.

use laravel::db::{self, Values, seeder};
use laravel::model::create;
use laravel::time::{Dates, ToSpan};

use crate::demo;
use crate::models::User;

pub const POSTS: i64 = 150;

/// A small fixed-seed generator (xorshift), so every reset seeds the same rows.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number in `0..n`.
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }

    /// `true` `percent` times in a hundred.
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

const AUTHORS: [(&str, &str); 9] = [
    ("Amira Haddad", "amira@example.com"),
    ("Ben Okafor", "ben@example.com"),
    ("Chloe Martin", "chloe@example.com"),
    ("Diego Alvarez", "diego@example.com"),
    ("Elena Petrova", "elena@example.com"),
    ("Farah Khan", "farah@example.com"),
    ("Gustav Lind", "gustav@example.com"),
    ("Hana Sato", "hana@example.com"),
    ("Isaac Mensah", "isaac@example.com"),
];

const TAGS: [&str; 14] = [
    "rust",
    "laravel",
    "php",
    "react",
    "vue",
    "svelte",
    "inertia",
    "tailwind",
    "sqlite",
    "postgres",
    "performance",
    "security",
    "testing",
    "deployment",
];

const CATEGORIES: [&str; 6] = ["News", "Guides", "Releases", "Tutorials", "Case studies", "Community"];

const SUBJECTS: [&str; 18] = [
    "admin panels",
    "table filters",
    "bulk actions",
    "relation managers",
    "dashboard widgets",
    "form wizards",
    "file uploads",
    "global search",
    "dark mode",
    "right-to-left layouts",
    "database notifications",
    "soft deletes",
    "rich text editing",
    "rate limiting",
    "background jobs",
    "multi-panel apps",
    "custom pages",
    "chart widgets",
];

const TECHS: [&str; 10] = [
    "Rust",
    "Laravel",
    "React",
    "Vue",
    "Svelte",
    "Inertia",
    "SQLite",
    "PostgreSQL",
    "Tailwind CSS",
    "shadcn/ui",
];

const OPENINGS: [&str; 8] = [
    "This post walks through",
    "We spent a week on",
    "A short field report on",
    "Our team keeps getting asked about",
    "Here is what we learned about",
    "A practical look at",
    "Notes from rebuilding",
    "Everything you need to know about",
];

const COMMENTS: [&str; 20] = [
    "Great write-up, thanks!",
    "This saved me an afternoon.",
    "Could you share the full example?",
    "We hit the same issue last month.",
    "Bookmarked for the next sprint.",
    "How does this behave with thousands of rows?",
    "Nice, the filters part was exactly what I needed.",
    "Any plans to cover testing next?",
    "Works great with SQLite in production for us.",
    "The right-to-left screenshots look perfect.",
    "Small typo in the second paragraph.",
    "Shared this with the whole team.",
    "Clear and to the point.",
    "Would love a video version of this.",
    "Tried it this morning and it just worked.",
    "What about PostgreSQL?",
    "The bulk actions tip is gold.",
    "Thanks for keeping it short.",
    "This is why we picked AlfaKit.",
    "Looking forward to the next post.",
];

fn title(dice: &mut Dice, number: i64) -> String {
    let subject = dice.pick(&SUBJECTS);
    let tech = dice.pick(&TECHS);

    match number % 8 {
        0 => format!("Shipping {subject} with {tech}"),
        1 => format!("{} tips for better {subject}", 3 + dice.below(8)),
        2 => format!("Why we moved our {subject} to {tech}"),
        3 => format!("A first look at {subject} in {tech}"),
        4 => format!("Benchmarking {subject} on {tech}"),
        5 => format!("The complete guide to {subject}"),
        6 => format!("{tech} and {subject}: lessons learned"),
        _ => format!("Getting started with {subject}"),
    }
}

fn body(dice: &mut Dice, title: &str) -> String {
    format!(
        "{} {}. We cover the setup, the pitfalls and what we would do differently.\n\nThe example uses {} and {}, and every step works on SQLite as well as PostgreSQL. Questions are welcome in the comments.",
        dice.pick(&OPENINGS),
        title.to_lowercase(),
        dice.pick(&TECHS),
        dice.pick(&TECHS),
    )
}

#[seeder(without_events)]
pub async fn demo() -> laravel::Result<()> {
    let now = laravel::now();
    let mut dice = Dice(0x5eed_a1fa_4b17_2026);

    let demo_user = create!(User::factory() {
        name: "Dana Demo",
        email: demo::EMAIL,
        password: demo::PASSWORD,
    })
    .await?;

    let mut authors = Vec::new();
    for (name, email) in AUTHORS {
        authors.push(create!(User::factory() { name: name, email: email }).await?.id as i64);
    }
    authors.push(demo_user.id as i64);

    for name in CATEGORIES {
        db::table("categories")
            .insert(
                Values::new()
                    .set("name", name)
                    .set("created_at", now.clone())
                    .set("updated_at", now.clone()),
            )
            .await?;
    }

    let mut tags = Vec::new();
    for name in TAGS {
        tags.push(
            db::table("tags")
                .insert_get_id(
                    Values::new()
                        .set("name", name)
                        .set("created_at", now.clone())
                        .set("updated_at", now.clone()),
                    "id",
                )
                .await?,
        );
    }

    for number in 1..=POSTS {
        let title = title(&mut dice, number);
        let body = body(&mut dice, &title);
        let status = match dice.below(100) {
            0..=54 => "published",
            55..=69 => "review",
            70..=91 => "draft",
            _ => "archived",
        };
        // Spread over the past year, newest last, so the latest posts are the highest keys.
        let age_hours = (POSTS - number) * 58 + dice.below(40) as i64;
        let created_at = now.minus(age_hours.hours());
        let updated_at = now.minus((age_hours * dice.below(60) as i64 / 100).hours());
        let author = if dice.chance(6) {
            None
        } else {
            Some(authors[dice.below(authors.len())])
        };

        let post = db::table("posts")
            .insert_get_id(
                Values::new()
                    .set("title", title)
                    .set("body", body)
                    .set("status", status)
                    .set("is_featured", status == "published" && dice.chance(25))
                    .set("author_id", author)
                    .set("created_at", created_at)
                    .set("updated_at", updated_at.clone())
                    .set("deleted_at", if number % 37 == 0 { Some(updated_at) } else { None }),
                "id",
            )
            .await?;

        let comments = if status == "published" {
            dice.below(7)
        } else {
            dice.below(2)
        };
        for _ in 0..comments {
            let at = now.minus((age_hours * dice.below(90) as i64 / 100).hours());
            db::table("comments")
                .insert(
                    Values::new()
                        .set("post_id", post)
                        .set("body", dice.pick(&COMMENTS))
                        .set("created_at", at.clone())
                        .set("updated_at", at),
                )
                .await?;
        }

        let first = dice.below(tags.len());
        for (index, offset) in (0..1 + dice.below(3))
            .map(|index| (index, index * 5))
            .collect::<Vec<_>>()
        {
            db::table("post_tag")
                .insert(
                    Values::new()
                        .set("post_id", post)
                        .set("tag_id", tags[(first + offset) % tags.len()])
                        .set("note", if index == 0 { Some("main") } else { None }),
                )
                .await?;
        }
    }

    showcase_items(&mut dice).await?;
    notifications(demo_user.id).await?;

    Ok(())
}

async fn showcase_items(dice: &mut Dice) -> laravel::Result<()> {
    const ITEMS: [&str; 24] = [
        "Spring catalogue",
        "Onboarding checklist",
        "Pricing page refresh",
        "Quarterly report",
        "Mobile app launch",
        "Customer survey",
        "Brand guidelines",
        "API reference",
        "Release notes 2.0",
        "Support playbook",
        "Partner programme",
        "Security review",
        "Hiring plan",
        "Webinar series",
        "Data migration",
        "Accessibility audit",
        "Newsletter template",
        "Product tour",
        "Roadmap update",
        "Design tokens",
        "Holiday campaign",
        "Status page",
        "Community forum",
        "Translation sprint",
    ];
    let statuses = ["draft", "review", "published"];
    let colors = ["#0f766e", "#f47a22", "#1b2a41", "#7c3aed", "#dc2626", "#0284c7"];
    let tag_sets = ["[\"php\",\"rust\"]", "[\"rust\"]", "[\"go\",\"rust\"]", "[\"php\"]"];

    for (index, title) in ITEMS.iter().enumerate() {
        let slug = title.to_lowercase().replace([' ', '.'], "-");
        let status = statuses[index % 3];
        let amount = format!("{}.{:02}", 10 + dice.below(990), dice.below(100));

        db::table("showcase_items")
            .insert(
                Values::new()
                    .set("title", *title)
                    .set("slug", slug.clone())
                    .set("email", format!("{slug}@example.com"))
                    .set("quantity", (dice.below(500) + 1) as f64)
                    .set("summary", format!("{title}: owner, scope and next steps."))
                    .set("category_id", (index % CATEGORIES.len() + 1) as i64)
                    .set("status", status)
                    .set("tags", tag_sets[index % tag_sets.len()])
                    .set("is_active", index % 4 != 0)
                    .set("accepted", index % 2 == 0)
                    .set("kind", if index % 3 == 0 { "video" } else { "article" })
                    .set("priority", if index % 5 == 0 { "high" } else { "low" })
                    .set(
                        "published_on",
                        format!("2026-{:02}-{:02}", 1 + index % 12, 1 + index % 28),
                    )
                    .set(
                        "published_at",
                        if status == "published" {
                            Some(format!("2026-{:02}-10 09:30:00", 1 + index % 12))
                        } else {
                            None
                        },
                    )
                    .set(
                        "starts_at",
                        format!("{:02}:{:02}:00", 8 + index % 10, (index * 15) % 60),
                    )
                    .set("color", colors[index % colors.len()])
                    .set("amount", amount)
                    .set("amount_cents", (dice.below(100_000) + 100) as i64)
                    .set("rating", (dice.below(11) * 10) as f64)
                    .set("keywords", "[\"alpha\",\"beta\"]")
                    .set("meta", "{\"owner\":\"marketing\"}")
                    .set("icon", "heroicon-o-star")
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
            )
            .await?;
    }

    Ok(())
}

async fn notifications(user: u64) -> laravel::Result<()> {
    use alfakit::notifications::{Notification, NotificationAction};

    Notification::make()
        .title("Welcome to the AlfaKit Rust demo")
        .body("Everything you change is visible to other visitors and is reset at the start of every hour.")
        .info()
        .actions([NotificationAction::make("posts")
            .label("Open posts")
            .url("/admin/posts")
            .mark_as_read()])
        .send_to_database(user)
        .await?;

    Notification::make()
        .title("Try the bulk actions")
        .body("Select a few posts and publish them in one go, or filter by author and status first.")
        .success()
        .send_to_database(user)
        .await?;

    Notification::make()
        .title("Switch to Arabic")
        .body("The panel is translated and works right to left: pick the language in the user menu.")
        .send_to_database(user)
        .await?;

    Ok(())
}
