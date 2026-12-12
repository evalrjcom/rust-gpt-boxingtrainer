use boxingtrainer::{
    lesson::{Move, Stance},
    sim::{Difficulty, Pattern, RecordedInput, Round, Session},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    name: String,
    difficulty: Difficulty,
    pattern: Pattern,
    stance: Stance,
    inputs: Vec<RecordedInput>,
    marks: [Option<usize>; 4],
    score: u32,
    errors: [u32; 3],
}

#[test]
fn recorded_tick_fixtures_reproduce_scoring_and_heatmap() {
    let fixtures: Vec<Fixture> =
        serde_json::from_str(include_str!("fixtures/replay-timing.json")).unwrap();

    for fixture in fixtures {
        let mut session = Session::new(
            Round::Drill(fixture.pattern),
            fixture.stance,
            fixture.difficulty,
            0,
        );
        let mut inputs = fixture.inputs.iter().peekable();
        while session.last.is_none() && session.elapsed < 1_000 {
            while let Some(event) = inputs.next_if(|event| event.tick == session.elapsed) {
                session.input(event.action);
            }
            session.tick();
        }

        let rep = session.last.as_ref().expect(&fixture.name);
        assert_eq!(rep.inputs(), fixture.inputs, "{}", fixture.name);
        assert_eq!(rep.timeline_ticks(), fixture.marks, "{}", fixture.name);
        assert_eq!(session.stats.score, fixture.score, "{}", fixture.name);
        let row = session.timing_errors(fixture.pattern);
        assert_eq!(
            [row.early, row.late, row.range],
            fixture.errors,
            "{}",
            fixture.name
        );

        // An empty exchange must not double-count the row that just finished.
        for pattern in Pattern::ALL
            .into_iter()
            .filter(|pattern| *pattern != fixture.pattern)
        {
            assert_eq!(
                session.timing_errors(pattern),
                Default::default(),
                "{}",
                fixture.name
            );
        }
        session.tick();
        assert_eq!(
            session.timing_errors(fixture.pattern),
            row,
            "{}",
            fixture.name
        );
    }
}

#[test]
fn retry_restores_context_and_stops_at_the_inclusive_out_point() {
    let mut session = Session::new(
        Round::Drill(Pattern::Jab),
        Stance::Southpaw,
        Difficulty::Rookie,
        0,
    );
    for tick in 0..289 {
        if tick == 130 {
            session.input(Move::RearSlip);
        }
        session.tick();
    }
    let rep = session.last.unwrap();
    assert!(rep.retry_segment(155, 155).is_none());
    assert!(rep.retry_segment(155, 289).is_none());

    let mut retry = rep.retry_segment(155, 167).unwrap();
    assert_eq!(retry.frame(), rep.frames[155]);
    assert_eq!(retry.stats.score, 0); // The contextual defense scored before the selection.
    assert_eq!(retry.segment_remaining(), Some(13));
    retry.input(Move::Cross);
    while !retry.finished {
        retry.tick();
    }
    assert_eq!(retry.elapsed, 168);
    assert_eq!(retry.segment_remaining(), Some(0));
    assert_eq!(retry.stats.score, 150);
    assert_eq!(retry.last.unwrap().events.counter, Some(167));
}

#[test]
fn retry_drops_an_early_diagnosis_from_before_the_selection() {
    let mut run = Session::new(
        Round::Drill(Pattern::Jab),
        Stance::Orthodox,
        Difficulty::Rookie,
        0,
    );
    for tick in 0..289 {
        if tick == 20 {
            run.input(Move::RearSlip);
        }
        run.tick();
    }
    assert_eq!(run.stats.early, 1);
    let rep = run.last.unwrap();
    let mut retry = rep.retry_segment(133, 172).unwrap();
    while !retry.finished {
        retry.tick();
    }
    assert_eq!(retry.timing_errors(Pattern::Jab).early, 0);
    assert_eq!(
        retry.last.unwrap().cue,
        "Segment complete. No action scored inside this selection."
    );
}
