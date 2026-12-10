# Fixtures

Screen fixture samples with expected outcomes, per the seed design in spec 02 section 9: one positive sample and one benign near-miss per pattern family, across classes S1 to S11, covering visible high matches, a medium match overlapping a quotation, hidden-only imperatives, base64 and entity or escape encoded instructions, fake-authority claims, destructive-command bait, exfiltration asks, and benign text that quotes or discusses injection language without directing it at the reader.

Convention when the first set is built: one input file and one expected-outcome file per case, the expected file stating rule id, severity and action (refuse, warn and drop the overlapping quotation, or warn). Samples adapted from the seed sources named in spec 02 section 9 (deepset prompt-injections, AgentDojo strings, Agent Threat Rules shapes with their not-triggered cases, OWASP shapes paraphrased under CC BY-SA, and our own benign corpus) keep their licence constraints with them; scraped dumps and sets without a verifiable licence are not used.

Status: not yet built. No sample files exist here yet.
