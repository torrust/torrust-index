//! Tests for verification email template loading and rendering.
//!
//! # Index
//!
//! - `it_should_build_a_letter`
//! - `it_should_build_content`
//! - `it_should_use_the_embedded_template_when_the_override_file_is_missing`
//! - `it_should_use_the_override_file_when_it_exists`
//! - `do_nothing_filter_passes_through_string`

use std::fs;

use lettre::Message;
use tempfile::tempdir;
use tera::{Context, Tera};

use crate::mailer::{build_content, build_letter, build_templates_from_path, do_nothing_filter};

fn render_verification_template(templates: &Tera, verification_url: &str, username: &str) -> String {
    let mut context = Context::new();
    context.insert("verification", &verification_url);
    context.insert("username", &username);

    templates.render("html_verify_email", &context).unwrap()
}

#[test]
fn it_should_build_a_letter() {
    let builder = Message::builder()
        .from("from@a.b.c".parse().unwrap())
        .reply_to("reply@a.b.c".parse().unwrap())
        .to("to@a.b.c".parse().unwrap());

    let _letter = build_letter("https://a.b.c/", "user", builder).unwrap();
}

#[test]
fn it_should_build_content() {
    let (plain_body, html_body) = build_content("https://a.b.c/", "user").unwrap();
    assert_ne!(plain_body, "");
    assert_ne!(html_body, "");
}

#[test]
fn it_should_use_the_embedded_template_when_the_override_file_is_missing() {
    let directory = tempdir().unwrap();
    let override_path = directory.path().join("templates").join("verify.html");

    let templates = build_templates_from_path(&override_path).unwrap();
    let html = render_verification_template(&templates, "https://a.b.c/verify", "user");

    assert!(html.contains("https://a.b.c/verify"));
    assert!(html.contains("Welcome to Torrust, user."));
}

#[test]
fn it_should_use_the_override_file_when_it_exists() {
    let directory = tempdir().unwrap();
    let override_path = directory.path().join("templates").join("verify.html");
    fs::create_dir_all(override_path.parent().unwrap()).unwrap();
    fs::write(&override_path, "Override for {{ username }}: {{ verification }}").unwrap();

    let templates = build_templates_from_path(&override_path).unwrap();
    let html = render_verification_template(&templates, "https://a.b.c/override", "user");

    assert_eq!(html, "Override for user: https://a.b.c/override");
}

#[test]
fn do_nothing_filter_passes_through_string() {
    let mut tera = Tera::default();
    tera.register_filter("do_nothing", do_nothing_filter);
    tera.add_raw_template("passthrough", "{{ value | do_nothing }}").unwrap();

    let mut context = Context::new();
    context.insert("value", "hello world");

    assert_eq!(tera.render("passthrough", &context).unwrap(), "hello world");
}
