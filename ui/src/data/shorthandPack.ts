import type { SnippetDto } from "../ipc/types";

/**
 * Utility slash-prefixed starter snippets (safe against accidental prose collisions).
 */
export const STARTER_SNIPPETS: SnippetDto[] = [
  { trigger: "/date", body: "{date}", allowVars: true },
  { trigger: "/isodate", body: "{isodate}", allowVars: true },
  { trigger: "/time", body: "{time}", allowVars: true },
  { trigger: "/day", body: "{day}", allowVars: true },
  { trigger: "/year", body: "{year}", allowVars: true },
  { trigger: "/naira", body: "₦", allowVars: false },
  { trigger: "/gbp", body: "£", allowVars: false },
  { trigger: "/eur", body: "€", allowVars: false },
  { trigger: "/omw", body: "On my way!", allowVars: false },
  { trigger: "/ty", body: "Thank you!", allowVars: false },
  { trigger: "/lmk", body: "Let me know.", allowVars: false },
];

/**
 * Opt-in 70-entry shorthand expansion pack for fast typists.
 * All triggers are lowercase, unique, clash-free abbreviations without boundary punctuation.
 */
export const SHORTHAND_PACK: SnippetDto[] = [
  // Everyday & Messaging (25)
  { trigger: "abt", body: "about", allowVars: false },
  { trigger: "bcs", body: "because", allowVars: false },
  { trigger: "bcuz", body: "because", allowVars: false },
  { trigger: "msg", body: "message", allowVars: false },
  { trigger: "msgs", body: "messages", allowVars: false },
  { trigger: "pls", body: "please", allowVars: false },
  { trigger: "plz", body: "please", allowVars: false },
  { trigger: "thx", body: "thanks", allowVars: false },
  { trigger: "tyvm", body: "thank you very much", allowVars: false },
  { trigger: "tysm", body: "thank you so much", allowVars: false },
  { trigger: "tmrw", body: "tomorrow", allowVars: false },
  { trigger: "yday", body: "yesterday", allowVars: false },
  { trigger: "tday", body: "today", allowVars: false },
  { trigger: "tght", body: "thought", allowVars: false },
  { trigger: "rn", body: "right now", allowVars: false },
  { trigger: "nvm", body: "never mind", allowVars: false },
  { trigger: "idk", body: "I don't know", allowVars: false },
  { trigger: "idc", body: "I don't care", allowVars: false },
  { trigger: "imo", body: "in my opinion", allowVars: false },
  { trigger: "imho", body: "in my honest opinion", allowVars: false },
  { trigger: "tbh", body: "to be honest", allowVars: false },
  { trigger: "ngl", body: "not gonna lie", allowVars: false },
  { trigger: "btw", body: "by the way", allowVars: false },
  { trigger: "brb", body: "be right back", allowVars: false },
  { trigger: "gtg", body: "got to go", allowVars: false },

  // Work & Email (22)
  { trigger: "asap", body: "as soon as possible", allowVars: false },
  { trigger: "fyi", body: "for your information", allowVars: false },
  { trigger: "eod", body: "end of day", allowVars: false },
  { trigger: "eow", body: "end of week", allowVars: false },
  { trigger: "cob", body: "close of business", allowVars: false },
  { trigger: "ooo", body: "out of office", allowVars: false },
  { trigger: "wfh", body: "working from home", allowVars: false },
  { trigger: "eta", body: "estimated time of arrival", allowVars: false },
  { trigger: "tbd", body: "to be decided", allowVars: false },
  { trigger: "tba", body: "to be announced", allowVars: false },
  { trigger: "afaik", body: "as far as I know", allowVars: false },
  { trigger: "iirc", body: "if I recall correctly", allowVars: false },
  { trigger: "mgmt", body: "management", allowVars: false },
  { trigger: "dept", body: "department", allowVars: false },
  { trigger: "govt", body: "government", allowVars: false },
  { trigger: "approx", body: "approximately", allowVars: false },
  { trigger: "intl", body: "international", allowVars: false },
  { trigger: "acct", body: "account", allowVars: false },
  { trigger: "appt", body: "appointment", allowVars: false },
  { trigger: "mtg", body: "meeting", allowVars: false },
  { trigger: "fwd", body: "forward", allowVars: false },
  { trigger: "attn", body: "attention", allowVars: false },

  // Replies & Social (13)
  { trigger: "lmk", body: "let me know", allowVars: false },
  { trigger: "omw", body: "on my way", allowVars: false },
  { trigger: "np", body: "no problem", allowVars: false },
  { trigger: "yw", body: "you're welcome", allowVars: false },
  { trigger: "hmu", body: "hit me up", allowVars: false },
  { trigger: "wdym", body: "what do you mean", allowVars: false },
  { trigger: "wbu", body: "what about you", allowVars: false },
  { trigger: "hbu", body: "how about you", allowVars: false },
  { trigger: "smth", body: "something", allowVars: false },
  { trigger: "smh", body: "shaking my head", allowVars: false },
  { trigger: "ppl", body: "people", allowVars: false },
  { trigger: "congrats", body: "congratulations", allowVars: false },
  { trigger: "bday", body: "birthday", allowVars: false },

  // Quick Abbreviations & Time (10)
  { trigger: "esp", body: "especially", allowVars: false },
  { trigger: "prob", body: "probably", allowVars: false },
  { trigger: "def", body: "definitely", allowVars: false },
  { trigger: "obv", body: "obviously", allowVars: false },
  { trigger: "tho", body: "though", allowVars: false },
  { trigger: "thru", body: "through", allowVars: false },
  { trigger: "mins", body: "minutes", allowVars: false },
  { trigger: "hrs", body: "hours", allowVars: false },
  { trigger: "wknd", body: "weekend", allowVars: false },
  { trigger: "xmas", body: "Christmas", allowVars: false },
];
