use url::Url;

use crate::collaborators::{ForgeAuthentication, ForgeConfiguration, ForgeKind};

fn token_authentication() -> ForgeAuthentication {
    ForgeAuthentication::TokenEnvironment {
        variable: "BEZOTCORP_TEST_FORGE_TOKEN".to_string(),
    }
}

#[test]
fn loopback_http_is_allowed_for_authenticated_git_transport() {
    let configuration = ForgeConfiguration::new(
        ForgeKind::Gitea,
        "http://127.0.0.1:3000",
        token_authentication(),
    )
    .expect("loopback HTTP forge must be accepted");

    let remote = Url::parse("http://127.0.0.1:3000/owner/repository.git")
        .expect("test remote must be valid");

    assert!(configuration.uses_loopback_http());
    assert!(configuration.allows_authenticated_git_transport(&remote));
}

#[test]
fn non_loopback_http_forge_is_rejected() {
    assert!(ForgeConfiguration::new(
        ForgeKind::Gitea,
        "http://192.168.1.10:3000",
        token_authentication(),
    )
    .is_err());
}

#[test]
fn https_remains_allowed_for_authenticated_git_transport() {
    let configuration = ForgeConfiguration::new(
        ForgeKind::Gitea,
        "https://git.example.test",
        token_authentication(),
    )
    .expect("HTTPS forge must be accepted");

    let remote = Url::parse("https://git.example.test/owner/repository.git")
        .expect("test remote must be valid");

    assert!(!configuration.uses_loopback_http());
    assert!(configuration.allows_authenticated_git_transport(&remote));
}

#[test]
fn loopback_configuration_does_not_allow_non_loopback_http_remote() {
    let configuration = ForgeConfiguration::new(
        ForgeKind::Gitea,
        "http://127.0.0.1:3000",
        token_authentication(),
    )
    .expect("loopback HTTP forge must be accepted");

    let remote = Url::parse("http://192.168.1.10:3000/owner/repository.git")
        .expect("test remote must be valid");

    assert!(!configuration.allows_authenticated_git_transport(&remote));
}

#[test]
fn localhost_http_remote_is_allowed() {
    let configuration = ForgeConfiguration::new(
        ForgeKind::Gitea,
        "http://localhost:3000",
        token_authentication(),
    )
    .expect("localhost forge must be accepted");

    let remote = Url::parse("http://localhost:3000/owner/repository.git")
        .expect("test remote must be valid");

    assert!(configuration.allows_authenticated_git_transport(&remote));
}
