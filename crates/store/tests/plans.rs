//! Plans as they are kept: one for a job at a time, checked by number, and told to whoever has to know.

mod common;

use common::*;
use hopper_domain::RefusalKind::{Conflict, Forbidden, NotFound};
use hopper_domain::plans::{
    Change, Check, Evidence, Finding, ItemAnswer, ItemId, ItemState, Outcome, Report, Seen, Stage,
    StepKind,
};
use hopper_domain::tickets::{TicketNumber, TicketState};
use hopper_domain::{AgentId, Caller::Human, JobId, WorksiteKey};
use hopper_protocol::*;
use hopper_store::{CopyRecord, Store};

/// Job 1 holds a ticket and has a working copy.
fn start(store: &Store) -> TicketNumber {
    crew(store);
    let copy = CopyRecord {
        path: "/copies/1".into(),
        branch: "job/1".into(),
        base: "refs/heads/main".into(),
        subfolder: None,
    };
    store.keep_copy(&JobId::mint(1), &copy, 5).expect("a copy");
    let number = ready(store, "work");
    moved(store, &operator(1), number, TicketAction::Claim);
    number
}

fn end(store: &Store, tree: &str) -> Plan {
    let ended = store.end_plan_step(&operator(1), "did it", tree, 40);
    ended.expect("ends")
}

fn checked(store: &Store, plan: &Plan, report: Report, tree: &str) -> Plan {
    let Stage::Checking { check } = plan.plan.stage else {
        panic!("not being checked: {:?}", plan.plan.stage);
    };
    let outcome = Outcome::Reported(report);
    let after = store.plan_checked(plan.id, check, (&outcome, &[]), tree, 50);
    after.expect("takes it").expect("it waits for this check")
}

fn found(what: &str) -> Report {
    Report {
        blocking: vec![Finding {
            wrong: what.into(),
            evidence: Evidence {
                seen: Seen::Reproduced,
                how: "run it".into(),
            },
        }],
        ..Report::default()
    }
}

/// What Hopper told an agent in its direct line.
fn told(store: &Store, agent: &AgentId) -> Vec<String> {
    let line = store.agent(agent).expect("an agent").conversation_id;
    let posts = store.posts(&Human, line, None, None).expect("posts").posts;
    for post in &posts {
        assert_eq!((&post.author, post.receipts.len()), (&Person::Program, 1));
    }
    posts.into_iter().map(|post| post.text).collect()
}

fn hold(plan: &Plan) -> u32 {
    match plan.plan.stage {
        Stage::Held { hold, .. } => hold,
        ref other => panic!("not held: {other:?}"),
    }
}

#[test]
fn a_step_is_measured_from_where_it_began_and_a_plan_keeps_what_was_found() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let filed = file_plan(
        &store,
        1,
        &[ticket],
        &[StepKind::Design, StepKind::Build],
        30,
    );
    let filed = filed.expect("a plan");
    assert_eq!(store.due_check(filed.id), Ok(None));

    let design = end(&store, "ignored");
    let due = store.due_check(design.id).expect("reads").expect("due");
    assert_eq!((due.check, due.step_tree.as_str()), (1, "start"));
    assert_eq!(due.copy.path, "/copies/1");
    let after = checked(&store, &design, found("no example"), "seen");
    assert_eq!(after.plan.stage, Stage::Working);

    // A step that goes on is measured from the same start.
    let fix = [(
        ItemId::Blocking(1),
        ItemAnswer::Fixed,
        "added one".to_owned(),
    )];
    store
        .answer_plan_items(&operator(1), &fix, 45)
        .expect("answers");
    let again = end(&store, "later");
    assert_eq!(store.due_checks().expect("reads")[0].step_tree, "start");
    let report = Report {
        fixes: vec![hopper_domain::plans::Fix {
            item: ItemId::Blocking(1),
            fixed: true,
            remark: "yes".into(),
        }],
        ..Report::default()
    };
    let passed = checked(&store, &again, report, "designed");
    assert_eq!(passed.plan.steps[0].items[0].state, ItemState::Resolved);
    let build = end(&store, "ignored");
    let due = store.due_check(build.id).expect("reads").expect("due");
    assert_eq!(
        (due.step_tree.as_str(), due.end_tree.as_str()),
        ("designed", "ignored")
    );
    assert_eq!(due.start_tree, "base");

    // All of it is still there for the next server.
    drop(store);
    let store = folder.open();
    assert_eq!(store.due_checks().expect("reads"), [due]);
    assert_eq!(store.plan(&Human, build.id), Ok(build));
}

#[test]
fn a_job_has_one_open_plan_and_its_tickets_wait_for_it() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let free = ready(&store, "not claimed");
    assert_eq!(
        refused(file_plan(&store, 1, &[free], &[StepKind::Build], 30)),
        Conflict
    );
    assert_eq!(
        refused(store.end_plan_step(&operator(1), "x", "t", 30)),
        Conflict
    );
    let plan = file_plan(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a plan");
    assert_eq!(
        refused(file_plan(&store, 1, &[ticket], &[StepKind::Build], 31)),
        Conflict
    );

    let finish = act(TicketAction::Finish, "done");
    let try_it = || store.act_on_ticket(&operator(1), &repo(), ticket, &finish, 32);
    assert_eq!(refused(try_it()), Conflict);
    checked(&store, &end(&store, "t"), Report::default(), "t");
    assert_eq!(try_it().expect("finished").state, TicketState::Done);

    moved(&store, &operator(1), free, TicketAction::Claim);
    let next = file_plan(&store, 1, &[free], &[StepKind::Build], 60).expect("another plan");
    let ids = |worksite: Option<WorksiteKey>, agent: Option<AgentId>, over| {
        let all = store
            .plans(worksite.as_ref(), agent.as_ref(), over)
            .expect("lists");
        all.iter().map(|plan| plan.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(None, None, false), [next.id]);
    assert_eq!(
        ids(Some(repo()), Some(AgentId::mint(1)), true),
        [next.id, plan.id]
    );
    assert_eq!(ids(Some(other()), None, true), [0; 0]);
    assert_eq!(ids(None, Some(AgentId::mint(2)), true), [0; 0]);
    assert_eq!(
        refused(store.plans(Some(&key("/nowhere")), None, true)),
        NotFound
    );
}

#[test]
fn a_held_plan_waits_for_the_person_or_its_own_foreman() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let plan = file_plan(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a plan");
    let checking = end(&store, "t");
    let failed = Outcome::Failed("it took too long".into());
    let held = store.plan_checked(plan.id, 1, (&failed, &[]), "t", 50);
    let held = held.expect("takes it").expect("due");
    assert_eq!(
        store.plan_checked(plan.id, 1, (&failed, &[]), "t", 51),
        Ok(None)
    );
    let mut steps = checking.plan.steps;
    steps[0].checks.push(Check {
        number: 1,
        used: vec![],
    });
    assert_eq!(steps, held.plan.steps);
    assert_eq!(told(&store, &AgentId::mint(1)), [""; 0]);
    let heard = told(&store, &floor_agent(1));
    assert!(
        heard.len() == 1 && heard[0].contains("job-1 is held"),
        "{heard:?}"
    );
    assert_eq!(told(&store, &floor_agent(2)), [""; 0]);

    let go_on = ActOnPlan::Continue {
        hold: hold(&held),
        text: String::new(),
    };
    let answer = |who: &_, what: &ActOnPlan| store.act_on_plan(who, plan.id, what, "now", 60);
    for stranger in [operator(1), operator(2), foreman(2)] {
        assert_eq!(refused(answer(&stranger, &go_on)), Forbidden);
    }
    let again = answer(&foreman(1), &go_on).expect("checked again");
    assert_eq!(again.plan.stage, Stage::Checking { check: 3 });
    // A result of the first check comes too late for the third.
    assert_eq!(
        store.plan_checked(plan.id, 1, (&failed, &[]), "t", 61),
        Ok(None)
    );
    assert_eq!(refused(answer(&Human, &go_on)), Conflict);
    let words = told(&store, &AgentId::mint(1));
    assert!(
        words[0].starts_with("The foreman had the plan go on"),
        "{words:?}"
    );

    let stop = ActOnPlan::Stop {
        text: "not needed".into(),
    };
    assert_eq!(refused(answer(&operator(1), &stop)), Forbidden);
    let stopped = answer(&Human, &stop).expect("stops");
    assert!(matches!(stopped.plan.stage, Stage::Stopped { .. }));
    assert_eq!(
        store.plan_checked(plan.id, 3, (&failed, &[]), "t", 70),
        Ok(None)
    );
    let words = told(&store, &AgentId::mint(1));
    assert!(words[1].contains("not needed"), "{words:?}");
    assert_eq!(refused(answer(&Human, &stop)), Conflict);
}

#[test]
fn a_plan_is_read_by_those_who_work_with_it() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let one = AgentId::mint(1);
    assert_eq!(refused(store.plan_of(&operator(1), &one)), NotFound);
    let plan = file_plan(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a plan");
    for (who, may) in [
        (Human, true),
        (foreman(1), true),
        (operator(1), true),
        (operator(2), false),
        (foreman(2), false),
    ] {
        assert_eq!(store.plan(&who, plan.id).is_ok(), may, "{who:?}");
        assert_eq!(store.plan_of(&who, &one).is_ok(), may, "{who:?}");
    }
    assert_eq!(refused(store.plan(&Human, 99)), NotFound);
    let change = Change {
        reason: "why".into(),
        later_steps: Some(vec![]),
        ..Change::default()
    };
    assert_eq!(refused(store.change_plan(&Human, &change, 31)), Forbidden);
}

#[test]
fn a_plan_ends_with_its_job() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let plan = file_plan(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a plan");
    end(&store, "t");
    let before = store.changes_after(None).expect("feed").cursor;
    let closed = store.close_agent(&Human, &AgentId::mint(1), None, 60);
    closed.expect("closes");
    let after = store.plan(&Human, plan.id).expect("reads");
    assert!(matches!(after.plan.stage, Stage::Stopped { .. }));
    assert_eq!(store.due_checks(), Ok(vec![]));
    let feed = store.changes_after(Some(before)).expect("feed").changes;
    let told = ChangeBody::PlanChanged { plan_id: plan.id };
    assert_eq!(feed.iter().filter(|c| c.body == told).count(), 1);
}

#[test]
fn a_later_plan_is_measured_from_what_the_last_checker_saw() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let filed = |now| file_plan(&store, 1, &[ticket], &[StepKind::Build], now).expect("a plan");
    let from = |plan: &Plan| {
        let due = store.due_check(plan.id).expect("reads");
        due.expect("due").start_tree
    };
    filed(30);
    let first = end(&store, "built");
    assert_eq!(from(&first), "base");
    checked(&store, &first, Report::default(), "built");

    // What a stopped plan left behind was checked by nobody, so the one after it starts at the same place.
    let second = filed(60);
    store
        .act_on_plan(
            &Human,
            second.id,
            &ActOnPlan::Stop { text: "no".into() },
            "half",
            61,
        )
        .expect("stops");
    filed(70);
    assert_eq!(from(&end(&store, "rebuilt")), "built");
}

#[test]
fn a_plan_that_was_stored_before_findings_had_evidence_still_opens_and_goes_on() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    file_plan(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a plan");
    let ended = end(&store, "built");
    checked(&store, &ended, found("no example"), "built");
    let raw = folder.raw();
    let item = "$.steps[0].items[0].evidence";
    let had = raw.query_row("SELECT json_type(body, ?1) FROM plans", [item], |row| {
        row.get::<_, String>(0)
    });
    assert_eq!(had.expect("reads"), "object");
    raw.execute("UPDATE plans SET body = json_remove(body, ?1)", [item])
        .expect("writes");

    let old = store.plan(&Human, ended.id).expect("opens");
    let fault = &old.plan.steps[0].items[0];
    assert_eq!(
        (fault.text.as_str(), &fault.evidence),
        ("no example", &None)
    );
    let fix = [(ItemId::Blocking(1), ItemAnswer::Fixed, "done".to_owned())];
    let gone_on = store.answer_plan_items(&operator(1), &fix, 45);
    gone_on.expect("answers");
    assert!(matches!(
        end(&store, "again").plan.stage,
        Stage::Checking { .. }
    ));
}
