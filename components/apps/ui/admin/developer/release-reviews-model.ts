/** The server's answer about the five reviews of one stored build. */
export type ReviewRole =
  "architecture" | "security" | "behaviour" | "interface" | "economics";
export type ReviewState =
  "passed" | "notApplicable" | "failed" | "running" | "missing";
export type Judge = "rules" | "browser" | "model";
export type Finding = {
  rule: string;
  subject: string;
  detail?: string;
  blocking: boolean;
};
export type Standpoint = {
  role: ReviewRole;
  state: ReviewState;
  instruction: string;
  review: {
    judgedBy: Judge;
    reviewer: string;
    instruction: string;
    findings: Finding[];
    evidence: unknown;
    createdAt: string;
  } | null;
  error: string | null;
};
/** Where one area stands, as far as every kind of reviewed version has it. */
export type Standing = Pick<Standpoint, "role" | "state" | "review"> & {
  error?: string | null;
};
export type Overview = {
  build: string;
  digest: string;
  author: string;
  releasable: boolean;
  reviews: Standpoint[];
};
export type ReviewAnswer = {
  overview: Overview;
  unfinished: { role: ReviewRole; reason: string }[];
};
/** The browser review runs outside of the server and is read again until it ends. */
export const measuring = (answer: ReviewAnswer | undefined) =>
  !!answer?.overview.reviews.some((r) => r.state === "running");
