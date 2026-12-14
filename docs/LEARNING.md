# Adaptive learning specification

## Learner model
Separate preference (enjoyment/explicit choices), cognitive state (mastery, misconceptions, prerequisite gaps), objective state (goals and desired application), effectiveness state (evidence of which strategies worked). Shared learner profile plus subject-specific overrides. Optional questionnaire asks goals, prior knowledge, desired depth/time and presentation preferences; skipping does not block import or learning. User can inspect/edit/delete each dimension, turn behavior collection off, and manually override difficulty or format. Teaching character memory is scoped to user and permissions.

## Teaching loop
1. Resolve objective, selected source scope, time, current knowledge and chapter coverage.
2. Retrieve passages and relevant graph concepts; identify missing prerequisites and source limits.
3. Build learning objectives and a source-backed lesson plan, selecting suitable formats based on outcomes, preferences, accessibility and cost.
4. Generate validated components, preserve original examples, label personalized/fictional scenarios, verify citations and coverage.
5. Render; allow expansion, alternate explanation, user notes, correction and external recommendation approval.
6. Observe permitted interaction and optional assessment; record evidence and uncertainty, not mere time spent.
7. Update learner state and future policy; preserve lesson revision and restore position on return.

The user can request unlimited deeper explanation and alternate formats. Store follow-up as a branch anchored to original concept, lesson and evidence. Never overwrite old answers by default. If a learner struggles, diagnose misconception or prerequisite, change strategy, then offer retest. Do not assume preferences are fixed learning styles or confuse satisfaction with effectiveness.

## Assessment and retention
Explored status reflects interaction; demonstrated mastery requires evidence. Proposed states: unseen, explored, developing, demonstrated, review suggested; confidence and timestamps separate. Use adaptive questions, open-ended teach-back, novel scenarios and practical applications; evaluate against rubrics, show rationale, let user challenge grading. Questions and answer keys trace to objectives/sources. Passive retention estimates never claim to know forgetting without evidence. Revision on demand, optional reminders only, no streaks or required daily learning.

## Learning paths and gap detection
Graph path planning over prerequisite edges, objective, source coverage, difficulty and evidence of mastery. User can branch, skip, reorder or return. Distinguish missing library coverage, missing prerequisite, unassessed understanding and demonstrated misconception. Recommendations explain which gap they address, expected effort, credibility, contrasting viewpoint and source; never treat book ownership as mastery. Avoid echo chambers by presenting relevant competing evidence and uncertainty.

## Teaching characters
Custom identity, style, personality, voice, optional recurring educational cast. Character does not alter facts. Scoped persistent memory and original visual assets. User controls character and mode per lesson. Narrative style can vary while preserving objectives and citations.

## Research mode
Paper-specific lessons: research question, hypothesis, method, dataset/experiment, results, limitations, uncertainty, citation network, comparison with other papers, practical implications. Preserve original figures/equations and citations; distinguish authors' findings from synthesis. arXiv preprints labeled as such where known. Updates offered separately, not retroactively substituted.

## Discovery
Concept-level recommendation pipeline: extract learning need -> search approved sources -> rank relevance, credibility, clarity, complexity, duration, novelty and fit -> show reason and source -> accept/reject -> persist approved material and feedback. Do not import external media without permission. Keep learner data local; external queries minimize disclosure.

## Proposed additions needing approval
Misconception registry details, mastery decay estimator, knowledge transfer tests, effectiveness attribution, cognitive load management, learning contracts, temporary sessions and profile reset semantics. Formal assessment and personalization evaluation in EVALUATION.md.
