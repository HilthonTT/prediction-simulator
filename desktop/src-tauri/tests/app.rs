use desktop::{App, compare::Comparison, hatchery::Settings};

#[test]
fn answers_every_question_of_the_window() {
    let app = App::default();
    let settings = Settings {
        retrain_every: 10,
        ..Settings::default()
    };
    app.start(&settings, 20.0); // also trains again, twice
    app.tick(5.0);
    assert!(app.egg(1).is_some() && app.egg(1_000_000).is_none());
    assert!(app.why(1).is_some() && app.why(1_000_000).is_none());
    assert!(app.log(None).len() > app.log(Some("supplies")).len());
    assert!(!app.log(Some("supplies")).is_empty() && app.log(Some("weather")).is_empty());
    let without_changes = app.what_if(1, &[]).unwrap();
    assert_ne!(app.what_if(1, &[Some(1.0); 16]).unwrap(), without_changes);
    app.configure(&Settings {
        nests: 0,
        ..settings.clone()
    });
    app.tick(1.0);

    app.forest();
    assert!(app.tree(0, &[], 0).is_some());
    assert!(app.tree(99, &[true, false, true], 399).is_some());
    assert!(app.tree(0, &[true; 50], 0).is_some());
    assert!(app.tree(100, &[], 0).is_none() && app.tree(0, &[], 400).is_none());

    app.models();
    assert!(app.decision_map(4, 13).is_some() && app.decision_map(4, 99).is_none());
    assert_eq!(app.compare(&settings, 2, 20).unwrap().len(), 54);
}

#[test]
fn a_comparison_can_stop_before_the_models_are_ready() {
    let (app, comparison) = (App::default(), Comparison::default());
    let world = || {
        comparison.stop();
        app.world()
    };
    let rules = comparison.run(world, &Settings::default(), 2, 20);
    assert!(rules.is_none());
}
