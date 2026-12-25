//! The ticket rules as a board uses them, case by case. Most cases come from airport's `tickets-*.test.ts`.

mod board;

use board::{Board, dockmaster, human, skipper};
use boathouse_domain::Caller;
use boathouse_domain::RefusalKind::{Conflict, Forbidden, Invalid};
use boathouse_domain::tickets::{
    Action, AssignOutcome, CloseReason, Seen, Standing, TicketState, UpdateKind,
};

const PROMOTE: Action = Action::Promote { rank: None };
const RELEASE: Action = Action::Release { rank: None };
const RETURN: Action = Action::Return { rank: None };
const CLOSE: Action = Action::Close {
    reason: CloseReason::Completed,
};

#[test]
fn the_second_claim_of_a_ready_ticket_loses() {
    let mut board = Board::new();
    let ticket = board.ready("race");
    board
        .act(&skipper(1), ticket, Action::Claim, "")
        .expect("first");
    let refusal = board.refused(&skipper(2), ticket, Action::Claim, "");
    assert_eq!(refusal.kind, Conflict);
    assert_eq!(
        refusal.message,
        "ticket #1 is held by boat bt_0000000000000001"
    );
    assert_eq!(board.kinds(ticket).last(), Some(&UpdateKind::Claim));
}

#[test]
fn a_skipper_neither_claims_nor_promotes_a_new_ticket() {
    let mut board = Board::new();
    let ticket = board.file("new only");
    assert_eq!(
        board.refused(&skipper(1), ticket, Action::Claim, "").kind,
        Conflict
    );
    assert_eq!(
        board.refused(&skipper(1), ticket, PROMOTE, "").kind,
        Forbidden
    );
}

#[test]
fn nobody_else_moves_a_held_ticket() {
    let mut board = Board::new();
    let ticket = board.held_by_boat_one("held");
    let other_dock = dockmaster(2);
    for (caller, action, kind) in [
        (&dockmaster(1), RELEASE, Conflict),
        (&skipper(2), Action::Claim, Conflict),
        (&skipper(2), Action::Block, Conflict),
        (&skipper(2), Action::Finish, Conflict),
        (&human(), RELEASE, Conflict),
        (&other_dock, CLOSE, Forbidden),
        (&skipper(1), CLOSE, Forbidden),
        (&dockmaster(1), PROMOTE, Conflict),
        (&dockmaster(1), Action::Rerank { rank: 1 }, Conflict),
        (&dockmaster(1), RETURN, Conflict),
    ] {
        assert_eq!(
            board.refused(caller, ticket, action, "why").kind,
            kind,
            "{action:?} by {caller:?}"
        );
    }
}

#[test]
fn a_late_action_is_refused_and_never_becomes_a_claim() {
    // Airport's clients sent the state they believed the ticket was in. A dockmaster's note on a claimed ticket that
    // had just been released arrived as "claimed", and claimed the ticket for the dockmaster.
    let mut board = Board::new();
    let ticket = board.held_by_boat_one("moved on");
    board
        .act(&skipper(1), ticket, RELEASE, "letting go")
        .expect("release");
    for action in [Action::Block, Action::Finish, RELEASE, RETURN] {
        assert_eq!(
            board.refused(&dockmaster(1), ticket, action, "late").kind,
            Conflict,
            "{action:?}"
        );
    }
    assert_eq!(board.state(ticket), TicketState::Ready);
}

#[test]
fn blocking_and_resuming_keep_the_time_of_the_claim() {
    let mut board = Board::new();
    let ticket = board.held_by_boat_one("pause");
    let since = board.hold_since(ticket);
    board
        .act(&skipper(1), ticket, Action::Block, "waiting for a key")
        .expect("block");
    assert_eq!(board.hold_since(ticket), since);
    board
        .act(&skipper(1), ticket, Action::Block, "and now for a review")
        .expect("new reason");
    board
        .act(&skipper(1), ticket, Action::Claim, "")
        .expect("resume");
    assert_eq!(board.hold_since(ticket), since);
    assert_eq!(board.state(ticket), TicketState::Claimed);
}

#[test]
fn a_done_ticket_goes_back_only_by_return_or_assignment() {
    let mut board = Board::new();
    let ticket = board.held_by_boat_one("finish");
    board
        .act(&skipper(1), ticket, Action::Finish, "shipped")
        .expect("done");
    for action in [Action::Claim, Action::Block, Action::Finish, RELEASE] {
        assert_eq!(
            board.refused(&skipper(1), ticket, action, "again").kind,
            Conflict
        );
    }
    assert_eq!(
        board.refused(&skipper(1), ticket, RETURN, "").kind,
        Forbidden
    );

    let sent_back = board
        .assign(&dockmaster(1), ticket, 1, None)
        .expect("assign");
    assert!(matches!(sent_back, AssignOutcome::Assigned(a) if a.sent_back));
    assert_eq!(
        board.refused(&skipper(2), ticket, Action::Claim, "").kind,
        Conflict
    );
    board
        .act(&skipper(1), ticket, Action::Claim, "")
        .expect("rework");
    assert!(
        board.assigned_boat(ticket).is_none(),
        "claiming uses the assignment up"
    );

    board
        .act(&skipper(1), ticket, Action::Finish, "again")
        .expect("done");
    board
        .act(&human(), ticket, RETURN, "")
        .expect("the person may return it");
    assert_eq!(board.state(ticket), TicketState::Ready);
}

#[test]
fn a_takeover_needs_an_assignment() {
    let mut board = Board::new();
    let ticket = board.held_by_boat_one("hand over");
    let seen = Seen::Skipper(board::boat(1));
    board
        .assign(&dockmaster(1), ticket, 2, Some(&seen))
        .expect("assign");
    board
        .act(&skipper(2), ticket, Action::Claim, "")
        .expect("take over");
    assert_eq!(board.kinds(ticket).last(), Some(&UpdateKind::Takeover));

    board
        .act(&skipper(2), ticket, Action::Block, "waiting")
        .expect("block");
    let seen = Seen::Skipper(board::boat(2));
    board
        .assign(&dockmaster(1), ticket, 1, Some(&seen))
        .expect("assign back");
    board
        .act(&skipper(1), ticket, Action::Claim, "")
        .expect("take over a blocked one");
    assert_eq!(board.state(ticket), TicketState::Claimed);
}

#[test]
fn who_may_close_a_held_ticket() {
    let mut board = Board::new();
    let ticket = board.held_by_boat_one("own boat");
    board
        .act(&dockmaster(1), ticket, CLOSE, "")
        .expect("over its own boat");

    let ticket = board.held_by_boat_one("person closes");
    board
        .act(&human(), ticket, CLOSE, "")
        .expect("over any boat");

    let ticket = board.ready("dockmaster holds");
    board
        .act(&dockmaster(1), ticket, Action::Claim, "")
        .expect("claim");
    board
        .act(&dockmaster(1), ticket, CLOSE, "")
        .expect("its own");

    let ticket = board.ready("person holds");
    board
        .act(&human(), ticket, Action::Claim, "")
        .expect("claim");
    assert_eq!(
        board.refused(&dockmaster(1), ticket, CLOSE, "").kind,
        Conflict
    );
    board.act(&human(), ticket, CLOSE, "").expect("their own");
    assert_eq!(
        board.refused(&human(), ticket, CLOSE, "").message,
        "ticket #4 is closed"
    );
}

#[test]
fn a_ticket_with_open_children_stays_open() {
    let mut board = Board::new();
    let parent = board.file("parent");
    let child = board.file_under("child", parent);
    let refusal = board.refused(&dockmaster(1), parent, CLOSE, "");
    assert_eq!(refusal.message, "ticket #1 has open tickets under it: #2");
    board
        .act(&dockmaster(1), child, CLOSE, "")
        .expect("child first");
    board
        .act(&dockmaster(1), parent, CLOSE, "")
        .expect("then parent");
}

#[test]
fn which_updates_need_words() {
    let mut board = Board::new();
    let ticket = board.held_by_boat_one("words");
    for action in [Action::Block, Action::Finish, RELEASE] {
        assert_eq!(
            board.refused(&skipper(1), ticket, action, " ").kind,
            Invalid,
            "{action:?}"
        );
    }
    // Claiming what you hold is a no-op without words, and with words it belongs in the conversation.
    let before = board.kinds(ticket).len();
    board
        .act(&skipper(1), ticket, Action::Claim, "  ")
        .expect("no-op");
    assert_eq!(board.kinds(ticket).len(), before);
    assert_eq!(
        board
            .refused(&skipper(1), ticket, Action::Claim, "halfway")
            .message,
        "you hold ticket #1 already: post in its conversation instead. To link a branch or a pull \
         request, claim it again without a text"
    );
}

#[test]
fn ranks_start_at_one() {
    let mut board = Board::new();
    let fresh = board.file("fresh");
    let zero = Some(0);
    let refused = board.refused(&human(), fresh, Action::Promote { rank: zero }, "");
    assert_eq!(refused.kind, Invalid);
    let ready = board.ready("ready");
    assert_eq!(
        board
            .refused(&human(), ready, Action::Rerank { rank: 0 }, "")
            .kind,
        Invalid
    );
    let held = board.held_by_boat_one("held");
    let refused = board.refused(&skipper(1), held, Action::Release { rank: zero }, "bye");
    assert_eq!(refused.kind, Invalid);
}

#[test]
fn promoted_tickets_go_on_top_and_released_ones_go_back_to_their_place() {
    let mut board = Board::new();
    let (a, b, c) = (board.ready("a"), board.ready("b"), board.ready("c"));
    assert_eq!(board.queue(), [c, b, a]);

    // Airport gave b its old rank 2 back beside whichever ticket held rank 2 by then.
    board.act(&skipper(1), b, Action::Claim, "").expect("claim");
    assert_eq!(board.queue(), [c, a]);
    board
        .act(&skipper(1), b, RELEASE, "not me")
        .expect("release");
    assert_eq!(board.queue(), [c, b, a]);

    board.act(&skipper(1), a, Action::Claim, "").expect("claim");
    board
        .act(&skipper(1), a, Action::Release { rank: Some(1) }, "urgent")
        .expect("release");
    assert_eq!(board.queue(), [a, c, b]);
    board
        .act(&human(), a, Action::Rerank { rank: 9 }, "")
        .expect("rerank");
    assert_eq!(board.queue(), [c, b, a]);
}

#[test]
fn assignment_refuses_when_the_holder_is_not_who_the_caller_saw() {
    let mut board = Board::new();
    let ctrl = dockmaster(1);
    let boat_held = board.held_by_boat_one("boat holds");
    let dock_held = board.ready("dockmaster holds");
    board
        .act(&ctrl, dock_held, Action::Claim, "")
        .expect("claim");
    let person_held = board.ready("person holds");
    board
        .act(&human(), person_held, Action::Claim, "")
        .expect("claim");

    let boat = Seen::Skipper(board::boat(1));
    let other_boat = Seen::Skipper(board::boat(2));
    let dock = Seen::Dockmaster(board::dockmaster_agent(1));
    let person = Seen::Human;
    for (ticket, seen, recorded) in [
        (boat_held, None, false),
        (boat_held, Some(&other_boat), false),
        (boat_held, Some(&dock), false),
        (boat_held, Some(&boat), true),
        (dock_held, None, false),
        (dock_held, Some(&boat), false),
        (dock_held, Some(&dock), true),
        (person_held, None, false),
        (person_held, Some(&dock), false),
        (person_held, Some(&person), true),
    ] {
        let outcome = board.assign(&ctrl, ticket, 2, seen).expect("allowed");
        assert_eq!(
            outcome != AssignOutcome::HolderChanged,
            recorded,
            "{ticket} seen {seen:?}"
        );
    }
    // The holder itself may be named again without saying who holds it.
    let outcome = board.assign(&ctrl, boat_held, 1, None).expect("allowed");
    assert_ne!(outcome, AssignOutcome::HolderChanged);
}

#[test]
fn who_may_be_assigned_what() {
    let mut board = Board::new();
    let fresh = board.file("fresh");
    let ready = board.ready("ready");
    let refused = |board: &mut Board, caller: Caller, ticket, boat| {
        board
            .assign(&caller, ticket, boat, None)
            .expect_err("refused")
            .kind
    };
    assert_eq!(refused(&mut board, skipper(1), ready, 1), Forbidden);
    assert_eq!(refused(&mut board, dockmaster(1), fresh, 1), Conflict);
    assert_eq!(
        refused(&mut board, dockmaster(1), ready, 3),
        Forbidden,
        "another dock's boat"
    );
    board.close_boat(2);
    assert_eq!(
        refused(&mut board, dockmaster(1), ready, 2),
        Conflict,
        "a closed boat"
    );
    board
        .assign(&human(), ready, 3, None)
        .expect("the person may pick any open boat");
}

#[test]
fn a_withdrawn_boat_waits_until_it_is_assigned_again() {
    let mut board = Board::new();
    let ticket = board.ready("withdrawn");
    board
        .assign(&dockmaster(1), ticket, 1, None)
        .expect("assign");
    board.withdraw(&dockmaster(1), ticket).expect("withdraw");
    let refusal = board.refused(&skipper(1), ticket, Action::Claim, "");
    assert_eq!(
        (refusal.kind, refusal.message.as_str()),
        (Forbidden, "ticket #1 was withdrawn from your boat")
    );
    board
        .assign(&dockmaster(1), ticket, 1, None)
        .expect("assign again");
    board
        .act(&skipper(1), ticket, Action::Claim, "")
        .expect("claim");

    // Withdrawing never stops a boat that already holds the ticket from picking it up again.
    board
        .assign(&dockmaster(1), ticket, 1, None)
        .expect("assign the holder");
    board.withdraw(&dockmaster(1), ticket).expect("withdraw");
    board
        .act(&skipper(1), ticket, Action::Block, "waiting")
        .expect("block");
    board
        .act(&skipper(1), ticket, Action::Claim, "")
        .expect("resume");
}

#[test]
fn an_undelivered_assignment_is_undone_whatever_happened_to_other_tickets() {
    let mut board = Board::new();
    let ticket = board.ready("meant for boat two");
    board
        .assign(&dockmaster(1), ticket, 1, None)
        .expect("first");
    let AssignOutcome::Assigned(second) = board
        .assign(&dockmaster(1), ticket, 2, None)
        .expect("second")
    else {
        panic!("nobody holds it");
    };
    // In airport this promotion moved the ticket down a rank, and the undo below was then skipped.
    board.ready("something else");
    assert!(board.undo(ticket, &second.undo));
    assert_eq!(board.assigned_boat(ticket), Some(board::boat(1)));

    // A later assignment, even to the same boat, is not undone.
    let AssignOutcome::Assigned(third) = board
        .assign(&dockmaster(1), ticket, 2, None)
        .expect("third")
    else {
        panic!("nobody holds it");
    };
    board
        .assign(&dockmaster(1), ticket, 2, None)
        .expect("fourth");
    assert!(!board.undo(ticket, &third.undo));
    assert_eq!(board.assigned_boat(ticket), Some(board::boat(2)));

    // Nor is one that the boat has already acted on.
    let AssignOutcome::Assigned(fifth) = board
        .assign(&dockmaster(1), ticket, 2, None)
        .expect("fifth")
    else {
        panic!("nobody holds it");
    };
    board
        .act(&skipper(2), ticket, Action::Claim, "")
        .expect("claim");
    assert!(!board.undo(ticket, &fifth.undo));
    assert_eq!(board.state(ticket), TicketState::Claimed);
}

#[test]
fn a_session_end_frees_its_tickets_and_keeps_another_boats_assignment() {
    let mut board = Board::new();
    let own = board.held_by_boat_one("assigned to itself");
    board.assign(&dockmaster(1), own, 1, None).expect("assign");
    let handed_over = board.held_by_boat_one("assigned to boat two");
    let seen = Seen::Skipper(board::boat(1));
    board
        .assign(&dockmaster(1), handed_over, 2, Some(&seen))
        .expect("assign");
    let done = board.held_by_boat_one("done");
    board
        .act(&skipper(1), done, Action::Finish, "shipped")
        .expect("done");

    assert_eq!(board.end_session(&board::boat(1)), [own, handed_over]);
    assert_eq!(board.assigned_boat(own), None);
    assert_eq!(board.assigned_boat(handed_over), Some(board::boat(2)));
    assert_eq!(
        board.kinds(own).last(),
        Some(&UpdateKind::ReleaseSessionEnd)
    );
    assert!(matches!(board.standing(done), Standing::Done));
}

#[test]
fn any_boat_in_the_place_may_claim_a_ticket_assigned_to_another() {
    // An open question carried over from airport (its issue 390): an assignment is guidance, and a claim by someone
    // else uses it up. This test is here so that a change of mind is a visible change.
    let mut board = Board::new();
    let ticket = board.ready("meant for boat one");
    board
        .assign(&dockmaster(1), ticket, 1, None)
        .expect("assign");
    board
        .act(&skipper(2), ticket, Action::Claim, "")
        .expect("claim");
    assert_eq!(board.assigned_boat(ticket), None);
}
