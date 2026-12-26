pub mod cache;
pub mod charts;
pub mod error;
pub mod handlers;

use crate::cache::Cache;
use crate::config::Config;
use axum::{Router, routing::get};
use minijinja::Environment;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: Arc<PgPool>,
    pub env: Arc<Environment<'static>>,
    pub cache: Arc<Cache>,
}

pub async fn serve(cfg: Arc<Config>, pool: Arc<PgPool>, cache: Arc<Cache>) -> anyhow::Result<()> {
    let env = Arc::new(build_template_env());
    let state = AppState {
        pool,
        env,
        cache: cache.clone(),
    };

    let app = build_router(state);

    let addr: std::net::SocketAddr = cfg.bind_addr.parse()?;
    tracing::info!("listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// Builds the application router. Split out of [`serve`] so tests can exercise
/// the real routes (including the cache middleware) through `tower::ServiceExt`
/// without binding a socket.
pub fn build_router(state: AppState) -> Router {
    let cache = state.cache.clone();
    Router::new()
        .route("/", get(handlers::index::handle))
        .route("/search", get(handlers::search::handle))
        .route("/player", get(handlers::player::handle))
        .route("/team/{slug}", get(handlers::team::handle))
        .route("/league", get(handlers::league::handle))
        .route("/leagues", get(handlers::leagues::handle))
        .route("/game/{wftda_game_id}", get(handlers::game::handle))
        .route("/about", get(handlers::about::handle))
        .route("/robots.txt", get(handlers::robots::handle))
        .route("/favicon.svg", get(handlers::favicon::svg))
        .route("/apple-touch-icon.png", get(handlers::favicon::apple_touch))
        .layer(axum::middleware::from_fn(move |req, next| {
            let c = cache.clone();
            async move { cache::middleware(req, next, c).await }
        }))
        .with_state(state)
}

pub fn build_template_env() -> Environment<'static> {
    let mut env = Environment::new();
    env.add_template("base.html", include_str!("../../templates/base.html"))
        .unwrap();
    env.add_template("index.html", include_str!("../../templates/index.html"))
        .unwrap();
    env.add_template("search.html", include_str!("../../templates/search.html"))
        .unwrap();
    env.add_template("player.html", include_str!("../../templates/player.html"))
        .unwrap();
    env.add_template("team.html", include_str!("../../templates/team.html"))
        .unwrap();
    env.add_template("league.html", include_str!("../../templates/league.html"))
        .unwrap();
    env.add_template("leagues.html", include_str!("../../templates/leagues.html"))
        .unwrap();
    env.add_template("game.html", include_str!("../../templates/game.html"))
        .unwrap();
    env.add_template("about.html", include_str!("../../templates/about.html"))
        .unwrap();
    env.add_template("robots.txt", include_str!("../../templates/robots.txt"))
        .unwrap();
    env
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    #[test]
    fn base_template_links_the_favicon_set() {
        let env = build_template_env();
        let html = env
            .get_template("base.html")
            .unwrap()
            .render(minijinja::context! {})
            .unwrap();
        for href in ["/favicon.svg", "/apple-touch-icon.png"] {
            assert!(html.contains(href), "base.html should link {href}");
        }
    }

    #[test]
    fn game_template_renders_chart_svg_verbatim() {
        let env = build_template_env();
        let home = minijinja::context! { title => "Home", score => 1, path => "home" };
        let away = minijinja::context! { title => "Away", score => 0, path => "away" };
        let score_chart = r#"<svg class="chart-test"><title>Score</title></svg>"#;
        let jam_chart = r#"<svg class="chart-test jam"><title>Jams</title></svg>"#;
        let html = env
            .get_template("game.html")
            .unwrap()
            .render(minijinja::context! {
                wftda_game_id => 1,
                date => "2026-01-01",
                home,
                away,
                score_chart,
                jam_chart,
            })
            .unwrap();
        assert!(html.contains(r#"<svg class="chart-test">"#));
        assert!(html.contains(r#"<svg class="chart-test jam">"#));
        assert!(!html.contains("&lt;svg"));
    }

    #[tokio::test]
    async fn favicon_routes_serve_assets_and_bypass_the_cache() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgresql://root@localhost/unused")
            .unwrap();
        let cache = Arc::new(Cache::new());
        let state = AppState {
            pool: Arc::new(pool),
            env: Arc::new(build_template_env()),
            cache: cache.clone(),
        };
        let app = build_router(state);

        let cases = [
            ("/favicon.svg", "image/svg+xml"),
            ("/apple-touch-icon.png", "image/png"),
        ];

        for (path, expected_type) in cases {
            let response = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "GET {path}");
            assert_eq!(
                response
                    .headers()
                    .get(header::CONTENT_TYPE)
                    .unwrap()
                    .to_str()
                    .unwrap(),
                expected_type,
                "GET {path} content type"
            );
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            assert!(!bytes.is_empty(), "GET {path} body");
            assert!(
                cache.get(path).is_none(),
                "GET {path} must bypass the HTML cache"
            );
        }
    }
}
