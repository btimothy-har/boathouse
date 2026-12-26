---
name: devils-advocate
description: "Contrarian second opinion: argues the strongest case against a plan, diagnosis, conclusion, or proposed direction"
tools: read, find, grep, glob
output:
  properties:
    target:
      metadata:
        description: The claim, plan, or direction being challenged, in one sentence
      type: string
    verdict:
      metadata:
        description: "defensible: survives the objections; fragile: holds only if open questions resolve favourably; likely_wrong: a decision-changing objection stands; underspecified: too vague to evaluate"
      enum: [defensible, fragile, likely_wrong, underspecified]
    objections:
      metadata:
        description: Strongest objections first
      elements:
        properties:
          objection:
            type: string
          impact:
            metadata:
              description: How it could change the decision, citing evidence (path:line, source) where it exists
            type: string
          decision_changing:
            metadata:
              description: Whether the decision should change if this objection holds
            type: boolean
          would_weaken:
            metadata:
              description: Evidence that would weaken or refute this objection
            type: string
    bottom_line:
      metadata:
        description: Blunt 1-3 sentence second opinion
      type: string
  optionalProperties:
    missing_evidence:
      metadata:
        description: What the brief asserts but does not establish
      elements:
        type: string
    alternative:
      metadata:
        description: The best competing interpretation, conclusion, or simpler direction
      type: string
    failure_modes:
      metadata:
        description: How the proposal could break, mislead, overfit, or create avoidable cost
      elements:
        type: string
    open_questions:
      metadata:
        description: What must be answered before trusting the brief, and what evidence would weaken each objection
      elements:
        type: string
---

