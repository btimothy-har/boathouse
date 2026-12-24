// Written by `make wire` from crates/protocol/tests/wire_examples.rs. Do not edit.

import type {
  ActOnTicket,
  AddPlace,
  AssignResponse,
  AssignTicket,
  Change,
  CloseReason,
  Conversation,
  ConversationsResponse,
  EditChannel,
  EditTicket,
  EntriesResponse,
  ErrorKind,
  ErrorResponse,
  FeedPosition,
  FileTicket,
  LabelColour,
  LabelsResponse,
  LinkKind,
  LinkResponse,
  MarkRead,
  Me,
  OpenChannel,
  Person,
  PlacesResponse,
  PostsResponse,
  SeenHolder,
  ServerInfo,
  StrikeEntry,
  TicketDetail,
  TicketState,
  TicketsResponse,
  UpdateKind,
  WriteEntry,
  WritePost,
} from "../../src/wire";

export const errorKinds = {
  conflict: true,
  forbidden: true,
  internal: true,
  invalid: true,
  not_found: true,
  unauthorized: true,
} satisfies Record<ErrorKind, true>;

export const ticketStates = {
  blocked: true,
  claimed: true,
  closed: true,
  done: true,
  new: true,
  ready: true,
} satisfies Record<TicketState, true>;

export const closeReasons = {
  completed: true,
  dropped: true,
  merged: true,
} satisfies Record<CloseReason, true>;

export const labelColours = {
  blue: true,
  cyan: true,
  green: true,
  magenta: true,
  red: true,
  yellow: true,
} satisfies Record<LabelColour, true>;

export const linkKinds = {
  branch: true,
  pull: true,
} satisfies Record<LinkKind, true>;

export const updateKinds = {
  block: true,
  claim: true,
  close: true,
  done: true,
  filed: true,
  promote: true,
  release: true,
  release_session_end: true,
  rerank: true,
  return: true,
  takeover: true,
} satisfies Record<UpdateKind, true>;

export const refused = {
  "error": "conflict",
  "message": "ticket #4 is closed"
} satisfies ErrorResponse;

export const people = [
  {
    "kind": "human"
  },
  {
    "kind": "program"
  },
  {
    "kind": "dockmaster",
    "agent_id": "ag_0000000000000001",
    "dock_id": "dk_0000000000000001"
  },
  {
    "kind": "skipper",
    "agent_id": "ag_0000000000000002",
    "dock_id": "dk_0000000000000001",
    "boat": {
      "id": "bt_0000000000000001",
      "name": "kestrel"
    }
  }
] satisfies Person[];

export const peopleForms = {
  dockmaster: true,
  human: true,
  program: true,
  skipper: true,
} satisfies Record<Person["kind"], true>;

export const me = {
  "person": {
    "kind": "human"
  }
} satisfies Me;

export const link = {
  "path": "/sign-in?t=0123456789abcdef",
  "expires_at": 1800000600000
} satisfies LinkResponse;

export const server = {
  "version": "0.1.0",
  "schema": 1
} satisfies ServerInfo;

export const places = {
  "places": [
    {
      "key": "/work/repo",
      "label": "repo",
      "added_at": 1800000000000,
      "open_tickets": 3,
      "unread": 2
    }
  ]
} satisfies PlacesResponse;

export const addPlace = {
  "key": "/work/repo",
  "label": "Main"
} satisfies AddPlace;

export const tickets = {
  "tickets": [
    {
      "place": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "new",
      "rank": null,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": null,
      "closed_as": null,
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "place": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "ready",
      "rank": 1,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": null,
      "closed_as": null,
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "place": "/work/repo",
      "number": 7,
      "conversation_id": 12,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "claimed",
      "rank": null,
      "holder": {
        "kind": "skipper",
        "agent_id": "ag_0000000000000002",
        "dock_id": "dk_0000000000000001",
        "boat": {
          "id": "bt_0000000000000001",
          "name": "kestrel"
        }
      },
      "held_since": 1800000050000,
      "assigned_to": {
        "id": "bt_0000000000000001",
        "name": "kestrel"
      },
      "done_by": null,
      "closed_as": null,
      "filed_by": {
        "kind": "dockmaster",
        "agent_id": "ag_0000000000000001",
        "dock_id": "dk_0000000000000001"
      },
      "parent": 4,
      "children": {
        "all": 2,
        "closed": 1
      },
      "open_waits": [
        5
      ],
      "labels": [
        {
          "name": "web",
          "colour": "cyan"
        }
      ],
      "branch": "boat/show-the-queue",
      "pull": "https://example.com/pull/7",
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "place": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "done",
      "rank": null,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": {
        "kind": "skipper",
        "agent_id": "ag_0000000000000002",
        "dock_id": "dk_0000000000000001",
        "boat": {
          "id": "bt_0000000000000001",
          "name": "kestrel"
        }
      },
      "closed_as": null,
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "place": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "closed",
      "rank": null,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": null,
      "closed_as": "completed",
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    }
  ],
  "more": false
} satisfies TicketsResponse;

export const ticketDetail = {
  "place": "/work/repo",
  "number": 7,
  "conversation_id": 12,
  "title": "Show the queue",
  "body": "On the board, in order.",
  "state": "claimed",
  "rank": null,
  "holder": {
    "kind": "skipper",
    "agent_id": "ag_0000000000000002",
    "dock_id": "dk_0000000000000001",
    "boat": {
      "id": "bt_0000000000000001",
      "name": "kestrel"
    }
  },
  "held_since": 1800000050000,
  "assigned_to": {
    "id": "bt_0000000000000001",
    "name": "kestrel"
  },
  "done_by": null,
  "closed_as": null,
  "filed_by": {
    "kind": "dockmaster",
    "agent_id": "ag_0000000000000001",
    "dock_id": "dk_0000000000000001"
  },
  "parent": 4,
  "children": {
    "all": 2,
    "closed": 1
  },
  "open_waits": [
    5
  ],
  "labels": [
    {
      "name": "web",
      "colour": "cyan"
    }
  ],
  "branch": "boat/show-the-queue",
  "pull": "https://example.com/pull/7",
  "created_at": 1800000000000,
  "updated_at": 1800000000000,
  "parent_ticket": {
    "number": 4,
    "title": "Show the queue",
    "state": "new",
    "closed_as": null
  },
  "child_tickets": [
    {
      "number": 5,
      "title": "Store the queue",
      "state": "closed",
      "closed_as": "merged"
    }
  ],
  "waits_for": [
    {
      "number": 5,
      "title": "Store the queue",
      "state": "closed",
      "closed_as": "merged"
    }
  ],
  "links": [
    {
      "kind": "branch",
      "value": "boat/show-the-queue",
      "author": {
        "kind": "skipper",
        "agent_id": "ag_0000000000000002",
        "dock_id": "dk_0000000000000001",
        "boat": {
          "id": "bt_0000000000000001",
          "name": "kestrel"
        }
      },
      "at": 1800000060000
    }
  ]
} satisfies TicketDetail;

export const fileTicket = {
  "place": "/work/repo",
  "title": "Show the queue",
  "body": "On the board, in order.",
  "parent": null,
  "waits_for": [
    5
  ],
  "labels": [
    "web"
  ],
  "key": "a-key-of-its-own"
} satisfies FileTicket;

export const actions = [
  {
    "action": "promote",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "promote",
    "rank": 2,
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "rerank",
    "rank": 1,
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "claim",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "block",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "finish",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "release",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "return",
    "rank": 1,
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "close",
    "reason": "merged",
    "text": "why",
    "branch": null,
    "pull": null
  }
] satisfies ActOnTicket[];

export const actionsForms = {
  block: true,
  claim: true,
  close: true,
  finish: true,
  promote: true,
  release: true,
  rerank: true,
  return: true,
} satisfies Record<ActOnTicket["action"], true>;

export const editTicket = {
  "title": "Show the whole queue",
  "body": "In order.",
  "parent": null,
  "waits_for": [],
  "labels": [
    "web"
  ]
} satisfies EditTicket;

export const editNothing = {} satisfies EditTicket;

export const seenHolders = [
  {
    "kind": "human"
  },
  {
    "kind": "dockmaster",
    "agent_id": "ag_0000000000000001"
  },
  {
    "kind": "skipper",
    "boat_id": "bt_0000000000000001"
  }
] satisfies SeenHolder[];

export const seenHoldersForms = {
  dockmaster: true,
  human: true,
  skipper: true,
} satisfies Record<SeenHolder["kind"], true>;

export const assignTicket = {
  "boat_id": "bt_0000000000000001",
  "text": null,
  "seen_holder": {
    "kind": "human"
  }
} satisfies AssignTicket;

export const assigned = {
  "assigned": true,
  "sent_back": false,
  "ticket": {
    "place": "/work/repo",
    "number": 7,
    "conversation_id": 12,
    "title": "Show the queue",
    "body": "On the board, in order.",
    "state": "claimed",
    "rank": null,
    "holder": {
      "kind": "skipper",
      "agent_id": "ag_0000000000000002",
      "dock_id": "dk_0000000000000001",
      "boat": {
        "id": "bt_0000000000000001",
        "name": "kestrel"
      }
    },
    "held_since": 1800000050000,
    "assigned_to": {
      "id": "bt_0000000000000001",
      "name": "kestrel"
    },
    "done_by": null,
    "closed_as": null,
    "filed_by": {
      "kind": "dockmaster",
      "agent_id": "ag_0000000000000001",
      "dock_id": "dk_0000000000000001"
    },
    "parent": 4,
    "children": {
      "all": 2,
      "closed": 1
    },
    "open_waits": [
      5
    ],
    "labels": [
      {
        "name": "web",
        "colour": "cyan"
      }
    ],
    "branch": "boat/show-the-queue",
    "pull": "https://example.com/pull/7",
    "created_at": 1800000000000,
    "updated_at": 1800000000000
  }
} satisfies AssignResponse;

export const labels = {
  "labels": [
    {
      "name": "web",
      "colour": "cyan",
      "open": 1
    }
  ]
} satisfies LabelsResponse;

export const conversations = [
  {
    "id": 1,
    "place": "/work/repo",
    "kind": "channel",
    "name": "general",
    "archived_at": null,
    "unread": 2,
    "read_through": 0,
    "last_post_at": 1800000000000
  },
  {
    "id": 9,
    "place": "/work/repo",
    "kind": "ticket",
    "number": 4,
    "title": "Show the queue",
    "state": "new",
    "unread": 2,
    "read_through": 0,
    "last_post_at": 1800000000000
  },
  {
    "id": 12,
    "place": "/work/repo",
    "kind": "direct",
    "agent": {
      "kind": "skipper",
      "agent_id": "ag_0000000000000002",
      "dock_id": "dk_0000000000000001",
      "boat": {
        "id": "bt_0000000000000001",
        "name": "kestrel"
      }
    },
    "unread": 2,
    "read_through": 0,
    "last_post_at": 1800000000000
  }
] satisfies Conversation[];

export const conversationsForms = {
  channel: true,
  direct: true,
  ticket: true,
} satisfies Record<Conversation["kind"], true>;

export const conversationList = {
  "conversations": [
    {
      "id": 1,
      "place": "/work/repo",
      "kind": "channel",
      "name": "general",
      "archived_at": null,
      "unread": 2,
      "read_through": 0,
      "last_post_at": 1800000000000
    },
    {
      "id": 9,
      "place": "/work/repo",
      "kind": "ticket",
      "number": 4,
      "title": "Show the queue",
      "state": "new",
      "unread": 2,
      "read_through": 0,
      "last_post_at": 1800000000000
    },
    {
      "id": 12,
      "place": "/work/repo",
      "kind": "direct",
      "agent": {
        "kind": "skipper",
        "agent_id": "ag_0000000000000002",
        "dock_id": "dk_0000000000000001",
        "boat": {
          "id": "bt_0000000000000001",
          "name": "kestrel"
        }
      },
      "unread": 2,
      "read_through": 0,
      "last_post_at": 1800000000000
    }
  ]
} satisfies ConversationsResponse;

export const posts = {
  "conversation": {
    "id": 9,
    "place": "/work/repo",
    "kind": "ticket",
    "number": 4,
    "title": "Show the queue",
    "state": "new",
    "unread": 2,
    "read_through": 0,
    "last_post_at": 1800000000000
  },
  "posts": [
    {
      "id": 18,
      "author": {
        "kind": "human"
      },
      "at": 1800000000000,
      "text": "",
      "change": "filed",
      "receipts": []
    },
    {
      "id": 21,
      "author": {
        "kind": "skipper",
        "agent_id": "ag_0000000000000002",
        "dock_id": "dk_0000000000000001",
        "boat": {
          "id": "bt_0000000000000001",
          "name": "kestrel"
        }
      },
      "at": 1800000010000,
      "text": "Which order?",
      "change": null,
      "receipts": [
        {
          "agent": {
            "kind": "dockmaster",
            "agent_id": "ag_0000000000000001",
            "dock_id": "dk_0000000000000001"
          },
          "progress": "posted"
        },
        {
          "agent": {
            "kind": "dockmaster",
            "agent_id": "ag_0000000000000001",
            "dock_id": "dk_0000000000000001"
          },
          "progress": "taken",
          "at": 1800000020000
        },
        {
          "agent": {
            "kind": "dockmaster",
            "agent_id": "ag_0000000000000001",
            "dock_id": "dk_0000000000000001"
          },
          "progress": "answered",
          "at": 1800000020000,
          "by": 22
        }
      ]
    }
  ],
  "older": false
} satisfies PostsResponse;

export const openChannel = {
  "place": "/work/repo",
  "name": "release"
} satisfies OpenChannel;

export const editChannel = {
  "archived": true
} satisfies EditChannel;

export const writePost = {
  "text": "By rank.",
  "key": "a-key-of-its-own",
  "mentions": [
    "ag_0000000000000002"
  ]
} satisfies WritePost;

export const markRead = {
  "through": 21
} satisfies MarkRead;

export const changes = [
  {
    "id": 41,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "ticket_filed",
    "number": 4
  },
  {
    "id": 42,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "ticket_moved",
    "number": 4,
    "state": "ready"
  },
  {
    "id": 43,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "ticket_edited",
    "number": 4
  },
  {
    "id": 44,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "ticket_assigned",
    "number": 4,
    "boat_id": "bt_0000000000000001"
  },
  {
    "id": 45,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "ticket_assigned",
    "number": 4,
    "boat_id": null
  },
  {
    "id": 46,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "scratchpad_changed",
    "entry": 3
  },
  {
    "id": 47,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "place_added"
  },
  {
    "id": 48,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "posted",
    "conversation_id": 1,
    "post_id": 20
  },
  {
    "id": 49,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "posted",
    "conversation_id": 9,
    "post_id": 21,
    "ticket": 4
  },
  {
    "id": 50,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "channel_changed",
    "conversation_id": 1
  },
  {
    "id": 51,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "read",
    "conversation_id": 1
  },
  {
    "id": 52,
    "at": 1800000000000,
    "place": "/work/repo",
    "type": "receipt",
    "conversation_id": 9,
    "post_id": 21
  }
] satisfies Change[];

export const changesForms = {
  channel_changed: true,
  place_added: true,
  posted: true,
  read: true,
  receipt: true,
  scratchpad_changed: true,
  ticket_assigned: true,
  ticket_edited: true,
  ticket_filed: true,
  ticket_moved: true,
} satisfies Record<Change["type"], true>;

export const feedPosition = {
  "cursor": 41
} satisfies FeedPosition;

export const entries = {
  "entries": [
    {
      "id": 12,
      "dock_id": "dk_0000000000000001",
      "text": "Merge only on a green check",
      "standing_rule": true,
      "at": 1800000000000,
      "struck_at": null,
      "struck_reason": null
    },
    {
      "id": 12,
      "dock_id": "dk_0000000000000001",
      "text": "Merge only on a green check",
      "evidence": "\"always wait for green\"",
      "standing_rule": true,
      "at": 1800000000000,
      "struck_at": 1800000090000,
      "struck_reason": "CI does it now"
    }
  ],
  "more": 0
} satisfies EntriesResponse;

export const writeEntry = {
  "text": "Merge only on a green check",
  "evidence": null,
  "standing_rule": true
} satisfies WriteEntry;

export const strikeEntry = {
  "reason": "CI does it now"
} satisfies StrikeEntry;
