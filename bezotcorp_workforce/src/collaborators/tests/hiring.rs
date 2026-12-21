use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::collaborators::{Hiring, Identity, Persona, RoleProfile};

#[test]
fn interrupted_recruitment_preserves_identity_and_persona() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("valid clock")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "workforce-recruitment-{}-{unique}",
        std::process::id(),
    ));
    fs::create_dir_all(&directory).expect("create directory");
    let identity = Identity::new("Alice", "Martin", "2026-01-01", "<svg/>")
        .expect("valid identity");
    let persona = Persona::new(
        "Curious", vec![], vec![], vec![],
        "Independent", "Direct", "Biographie", "Biography",
    ).expect("valid persona");
    let journal = serde_json::json!({
        "identity": identity,
        "persona": persona,
        "model": "original-model",
        "date": "2026-01-01",
    });
    fs::write(
        directory.join("recruitment.json"),
        serde_json::to_vec_pretty(&journal).expect("serialize journal"),
    ).expect("persist journal");
    identity.save(&directory).expect("install identity before interruption");

    let hiring = Hiring::new(
        &directory, "different-model", "BezotCorp", "Editor", RoleProfile::Editorial,
    );
    hiring.run().expect("recover recruitment without inference");
    hiring.run().expect("repeated hiring must be idempotent");
    assert!(!directory.join("recruitment.json").exists());
    let recovered = Persona::load(&directory).expect("load persona").expect("persona exists");
    assert_eq!(serde_json::to_value(recovered).unwrap(), journal["persona"]);
    let recovered = Identity::load(&directory).expect("load identity").expect("identity exists");
    assert_eq!(serde_json::to_value(recovered).unwrap(), journal["identity"]);
    let experiences: serde_json::Value = serde_json::from_slice(
        &fs::read(directory.join("experiences.json")).expect("read experiences"),
    ).expect("parse experiences");
    assert_eq!(experiences.as_array().unwrap().len(), 1);
    assert_eq!(experiences[0]["model"], "original-model");
    assert_eq!(experiences[0]["date"], "2026-01-01");
    fs::remove_dir_all(&directory).expect("remove directory");
}

#[test]
fn invalid_persona_prevents_partial_identity_installation() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("valid clock")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "workforce-invalid-recruitment-{}-{unique}",
        std::process::id(),
    ));
    fs::create_dir_all(&directory).expect("create directory");
    let identity = Identity::new("Alice", "Martin", "2026-01-01", "<svg/>")
        .expect("valid identity");
    let persona = Persona::new(
        "Curious", vec![], vec![], vec![],
        "Independent", "Direct", "Biographie", "Biography",
    ).expect("valid persona");
    let mut journal = serde_json::json!({
        "identity": identity,
        "persona": persona,
        "model": "original-model",
        "date": "2026-01-01",
    });
    journal["persona"]["personality"] = serde_json::json!("");
    let bytes = serde_json::to_vec_pretty(&journal).expect("serialize journal");
    fs::write(directory.join("recruitment.json"), &bytes).expect("persist journal");

    let hiring = Hiring::new(
        &directory, "different-model", "BezotCorp", "Editor", RoleProfile::Editorial,
    );
    let error = hiring.run().expect_err("invalid persona must be rejected");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(!directory.join("identity.json").exists());
    assert!(!directory.join("persona.json").exists());
    assert!(!directory.join("experiences.json").exists());
    assert_eq!(fs::read(directory.join("recruitment.json")).expect("journal preserved"), bytes);
    fs::remove_dir_all(&directory).expect("remove directory");
}

#[test]
fn conflicting_recruitment_preserves_existing_identity() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("valid clock")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "workforce-conflicting-recruitment-{}-{unique}",
        std::process::id(),
    ));
    fs::create_dir_all(&directory).expect("create directory");
    let existing = Identity::new("Alice", "Martin", "2026-01-01", "<svg/>")
        .expect("valid identity");
    existing.save(&directory).expect("persist existing identity");
    let original = fs::read(directory.join("identity.json")).expect("read identity");
    let conflicting = Identity::new("Emma", "Martin", "2026-01-01", "<svg/>")
        .expect("valid conflicting identity");
    let persona = Persona::new(
        "Curious", vec![], vec![], vec![],
        "Independent", "Direct", "Biographie", "Biography",
    ).expect("valid persona");
    let journal = serde_json::json!({
        "identity": conflicting,
        "persona": persona,
        "model": "original-model",
        "date": "2026-01-01",
    });
    let bytes = serde_json::to_vec_pretty(&journal).expect("serialize journal");
    fs::write(directory.join("recruitment.json"), &bytes).expect("persist journal");

    let hiring = Hiring::new(
        &directory, "different-model", "BezotCorp", "Editor", RoleProfile::Editorial,
    );
    let error = hiring.run().expect_err("conflicting identity must be rejected");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(fs::read(directory.join("identity.json")).expect("identity preserved"), original);
    assert!(!directory.join("persona.json").exists());
    assert!(!directory.join("experiences.json").exists());
    assert_eq!(fs::read(directory.join("recruitment.json")).expect("journal preserved"), bytes);
    fs::remove_dir_all(&directory).expect("remove directory");
}
