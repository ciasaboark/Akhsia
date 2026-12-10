//! Approvals the user chose to have remembered for a short while.
//!
//! A gate is opened only by the user's own answer to a request, for one kind of work on named things. While it is open,
//! later calls of that kind on those things need no further answer. Using it never makes it last longer. Anything in
//! doubt closes it: its time, a change of what it is about, or the user turning the option off. Gates are held in
//! memory only.

use std::time::{Duration, Instant, SystemTime};

/// A kind of work that can be allowed for a while. Which tools belong to which is decided next to the tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gate {
    PageLayout,
    ReportEdits,
    /// Query results and pictures of pages with their data, which are sent to the AI provider.
    ViewData,
    TestConnection,
    ReadJob,
    ReadSettings,
    QueryEdits,
    TemplateEdits,
    RunReport,
}

impl Gate {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 9] = [
        Self::PageLayout,
        Self::ReportEdits,
        Self::ViewData,
        Self::TestConnection,
        Self::ReadJob,
        Self::ReadSettings,
        Self::QueryEdits,
        Self::TemplateEdits,
        Self::RunReport,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::PageLayout => "Page layout",
            Self::ReportEdits => "Report edits",
            Self::ViewData => "View data",
            Self::TestConnection => "Test connection",
            Self::ReadJob => "Read job",
            Self::ReadSettings => "Read settings",
            Self::QueryEdits => "Query edits",
            Self::TemplateEdits => "Template edits",
            Self::RunReport => "Run report",
        }
    }

    /// What it lets through, in a few words.
    pub(crate) fn allows(self) -> &'static str {
        match self {
            Self::PageLayout => "Adding, changing and deleting page sets' widgets and layout",
            Self::ReportEdits => "Changing report details and prompts, and deleting prompts, queries and page sets",
            Self::ViewData => "Reading query results and un-redacted pictures of pages, which are sent to the AI provider",
            Self::TestConnection => "Testing the connection",
            Self::ReadJob => "Reading the scheduled job",
            Self::ReadSettings => "Reading these settings",
            Self::QueryEdits => "Adding and changing queries",
            Self::TemplateEdits => "Changing the template",
            Self::RunReport => "Running the report as it is now",
        }
    }

    /// The words of the box that lets calls of this gate through for a while. Every permission to change the report says
    /// the same thing, whichever prompt it is asked in.
    pub(crate) fn ticked_text(self) -> String {
        match self {
            Self::ViewData => "Allow the agent to view data returned by the queries".to_owned(),
            Self::PageLayout | Self::ReportEdits | Self::QueryEdits => format!("Allow editing this report for the next {} minutes", self.minutes()),
            _ => format!("Allow for the next {} minutes", self.minutes()),
        }
    }

    pub(crate) fn minutes(self) -> u64 {
        match self {
            Self::PageLayout => 10,
            // Data is short-lived on purpose: each look at it is a fresh decision.
            Self::ViewData => 2,
            Self::ReportEdits | Self::TestConnection | Self::ReadJob | Self::ReadSettings => 5,
            Self::QueryEdits | Self::TemplateEdits => 3,
            Self::RunReport => 2,
        }
    }

    pub(crate) fn lasts(self) -> Duration {
        Duration::from_secs(self.minutes() * 60)
    }
}

/// One thing a permission is about. Things are told apart by their ids, never by their names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Thing {
    Report(u64),
    Connection(u64),
    Template(String),
    Job(String),
    Setting(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Subject {
    pub(crate) thing: Thing,
    /// What the user knows it as.
    pub(crate) name: String,
    /// How it was when asked about. A gate does not outlive a change of this.
    pub(crate) state: String,
}

/// What one call needs, or what a gate lets through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Permission {
    pub(crate) gate: Gate,
    pub(crate) subjects: Vec<Subject>,
}

impl Permission {
    /// The things it is about, for the user.
    pub(crate) fn names(&self) -> String {
        match self.subjects.as_slice() {
            [one] => one.name.clone(),
            many => format!("{} settings", many.len()),
        }
    }

    /// Whether both are about the same things in the same state, whatever those are called now.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        self.gate == other.gate
            && self.subjects.len() == other.subjects.len()
            && self.subjects.iter().zip(&other.subjects).all(|(a, b)| a.thing == b.thing && a.state == b.state)
    }
}

/// What the user may be offered along with a request for approval.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Offer {
    /// The call is always asked about.
    #[default]
    Nothing,
    /// Calls like it may be let through for a while.
    Remember(Permission),
    /// The call creates a report, and edits of that report may be let through once it exists.
    EditNewReport,
}

/// The gates that are opened on a report that was just created.
pub(crate) const NEW_REPORT_GATES: [Gate; 2] = [Gate::PageLayout, Gate::ReportEdits];

/// A point in time by two clocks. The steady one cannot be set back but stands still while the computer sleeps, so the
/// wall clock is read too, and whichever says that more time has passed is believed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub(crate) steady: Instant,
    pub(crate) wall: SystemTime,
}

impl Moment {
    pub(crate) fn now() -> Self {
        Self { steady: Instant::now(), wall: SystemTime::now() }
    }

    fn since(self, earlier: Self) -> Duration {
        let steady = self.steady.saturating_duration_since(earlier.steady);
        steady.max(self.wall.duration_since(earlier.wall).unwrap_or_default())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Grant {
    pub(crate) id: u64,
    pub(crate) permission: Permission,
    opened: Moment,
    /// How often the user had taken permissions back when it was opened.
    revocations: u64,
}

impl Grant {
    pub(crate) fn remaining(&self, now: Moment) -> Duration {
        self.permission.gate.lasts().saturating_sub(now.since(self.opened))
    }
}

/// What it takes to judge a gate: the time, and how often the user has taken permissions back.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Check {
    pub(crate) now: Moment,
    pub(crate) revocations: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Gates {
    grants: Vec<Grant>,
    last_id: u64,
}

impl Gates {
    pub(crate) fn grants(&self) -> &[Grant] {
        &self.grants
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.grants.is_empty()
    }

    fn remove(&mut self, closes: impl Fn(&Grant) -> bool) -> Vec<Grant> {
        let (closed, kept) = std::mem::take(&mut self.grants).into_iter().partition(|grant| closes(grant));
        self.grants = kept;
        closed
    }

    /// Closes the gates whose time is up, or that were open before the user took permissions back.
    pub(crate) fn lapse(&mut self, check: Check) -> Vec<Grant> {
        self.remove(|grant| grant.revocations != check.revocations || grant.remaining(check.now).is_zero())
    }

    fn open_for(&self, gate: Gate, subject: &Subject) -> bool {
        self.grants.iter().any(|grant| {
            grant.permission.gate == gate
                && grant.permission.subjects.iter().any(|held| held.thing == subject.thing && held.state == subject.state)
        })
    }

    /// Whether everything `wanted` is about is let through right now. A gate for one of those things as it no longer
    /// is gets closed, so that changing it back does not bring the gate back.
    pub(crate) fn cover(&mut self, wanted: &Permission, check: Check) -> (bool, Vec<Grant>) {
        let mut closed = self.lapse(check);
        closed.extend(self.remove(|grant| {
            grant.permission.gate == wanted.gate
                && grant.permission.subjects.iter().any(|held| wanted.subjects.iter().any(|now| now.thing == held.thing && now.state != held.state))
        }));
        let covered = !wanted.subjects.is_empty() && wanted.subjects.iter().all(|subject| self.open_for(wanted.gate, subject));
        (covered, closed)
    }

    /// Opens a gate for what is not let through already, and returns its id. What already is keeps its old time.
    pub(crate) fn open(&mut self, wanted: &Permission, opened: Moment, check: Check) -> Option<u64> {
        self.cover(wanted, check);
        let subjects: Vec<Subject> = wanted.subjects.iter().filter(|subject| !self.open_for(wanted.gate, subject)).cloned().collect();
        if subjects.is_empty() {
            return None;
        }
        self.last_id += 1;
        let grant = Grant { id: self.last_id, permission: Permission { gate: wanted.gate, subjects }, opened, revocations: check.revocations };
        if grant.remaining(check.now).is_zero() {
            return None;
        }
        self.grants.push(grant);
        Some(self.last_id)
    }

    pub(crate) fn close(&mut self, ids: &[u64]) -> Vec<Grant> {
        self.remove(|grant| ids.contains(&grant.id))
    }

    pub(crate) fn clear(&mut self) -> Vec<Grant> {
        std::mem::take(&mut self.grants)
    }

    /// Every thing a gate is about, to ask how it is now.
    pub(crate) fn subjects(&self) -> Vec<(Gate, Thing)> {
        self.grants
            .iter()
            .flat_map(|grant| grant.permission.subjects.iter().map(|subject| (grant.permission.gate, subject.thing.clone())))
            .collect()
    }

    /// Closes the gates whose things have changed or are gone, and takes note of new names. `found` answers what
    /// [`Gates::subjects`] asked.
    pub(crate) fn keep_current(&mut self, asked: &[(Gate, Thing)], found: &[Option<Subject>]) -> Vec<Grant> {
        let answer = |gate: Gate, thing: &Thing| asked.iter().zip(found).find(|((of, about), _)| *of == gate && about == thing).map(|(_, found)| found);
        let closed = self.remove(|grant| {
            grant
                .permission
                .subjects
                .iter()
                .any(|held| answer(grant.permission.gate, &held.thing).is_some_and(|found| found.as_ref().is_none_or(|now| now.state != held.state)))
        });
        for grant in &mut self.grants {
            let gate = grant.permission.gate;
            for held in &mut grant.permission.subjects {
                if let Some(Some(now)) = answer(gate, &held.thing) {
                    held.name.clone_from(&now.name);
                }
            }
        }
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn permission(gate: Gate, things: &[(Thing, &str)]) -> Permission {
        let subjects = things.iter().map(|(thing, state)| Subject { thing: thing.clone(), name: "Sales".into(), state: (*state).into() }).collect();
        Permission { gate, subjects }
    }

    fn layout(report: u64) -> Permission {
        permission(Gate::PageLayout, &[(Thing::Report(report), "open")])
    }

    fn settings(keys: &[&str]) -> Permission {
        permission(Gate::ReadSettings, &keys.iter().map(|key| (Thing::Setting((*key).into()), "")).collect::<Vec<_>>())
    }

    fn after(start: Moment, seconds: u64) -> Moment {
        let passed = Duration::from_secs(seconds);
        Moment { steady: start.steady + passed, wall: start.wall + passed }
    }

    fn at(now: Moment) -> Check {
        Check { now, revocations: 0 }
    }

    #[test]
    fn nothing_is_let_through_until_a_gate_is_opened_for_exactly_that() {
        let start = Moment::now();
        let mut gates = Gates::default();
        assert!(!gates.cover(&layout(1), at(start)).0);
        gates.open(&layout(1), start, at(start));
        assert!(gates.cover(&layout(1), at(start)).0);
        assert!(!gates.cover(&layout(2), at(start)).0, "another report");
        for gate in Gate::ALL.into_iter().filter(|gate| *gate != Gate::PageLayout) {
            assert!(!gates.cover(&permission(gate, &[(Thing::Report(1), "open")]), at(start)).0, "{gate:?}");
        }
        assert!(!gates.cover(&permission(Gate::PageLayout, &[]), at(start)).0, "a permission about nothing");
        assert!(!gates.cover(&permission(Gate::PageLayout, &[(Thing::Connection(1), "open")]), at(start)).0);
    }

    #[test]
    fn a_gate_ends_on_time_however_often_it_is_used() {
        for gate in Gate::ALL {
            let start = Moment::now();
            let wanted = permission(gate, &[(Thing::Report(1), "open")]);
            let mut gates = Gates::default();
            gates.open(&wanted, start, at(start));
            let end = gate.minutes() * 60;
            for second in (0..end).step_by(7) {
                assert!(gates.cover(&wanted, at(after(start, second))).0);
                // Allowing it again adds nothing.
                assert_eq!(gates.open(&wanted, after(start, second), at(after(start, second))), None);
            }
            assert!(gates.cover(&wanted, at(after(start, end - 1))).0, "{gate:?}");
            let (covered, closed) = gates.cover(&wanted, at(after(start, end)));
            assert!(!covered && closed.len() == 1 && gates.is_empty(), "{gate:?}");
        }
        assert_eq!(Gate::ALL.map(Gate::minutes), [10, 5, 2, 5, 5, 5, 3, 3, 2]);
    }

    #[test]
    fn time_asleep_counts_and_a_clock_set_back_does_not_help() {
        let start = Moment::now();
        let slept = Moment { steady: start.steady + Duration::from_secs(1), wall: start.wall + Duration::from_secs(3600) };
        let set_back = Moment { steady: start.steady + Duration::from_secs(3600), wall: start.wall - Duration::from_secs(3600) };
        for now in [slept, set_back] {
            let mut gates = Gates::default();
            gates.open(&layout(1), start, at(start));
            assert!(!gates.cover(&layout(1), at(now)).0);
        }
    }

    #[test]
    fn taking_permissions_back_closes_every_gate_for_good() {
        let start = Moment::now();
        let mut gates = Gates::default();
        gates.open(&layout(1), start, at(start));
        let revoked = Check { now: start, revocations: 1 };
        assert!(!gates.cover(&layout(1), revoked).0 && gates.is_empty());
        // What was agreed to before permissions were taken back cannot be opened afterwards either.
        let mut gates = Gates::default();
        gates.open(&layout(1), start, revoked);
        assert!(!gates.cover(&layout(1), Check { now: start, revocations: 2 }).0);
    }

    #[test]
    fn a_change_of_the_thing_closes_its_gate_even_if_it_is_changed_back() {
        let start = Moment::now();
        let run = |state| permission(Gate::RunReport, &[(Thing::Report(1), state)]);
        let mut gates = Gates::default();
        gates.open(&run("a"), start, at(start));
        assert!(!gates.cover(&run("b"), at(start)).0);
        assert!(!gates.cover(&run("a"), at(start)).0);

        gates.open(&run("a"), start, at(start));
        gates.open(&layout(1), start, at(start));
        let asked = gates.subjects();
        let found = |state: &str, name: &str| Some(Subject { thing: Thing::Report(1), name: name.into(), state: state.into() });
        assert!(gates.keep_current(&asked, &[found("a", "Sales"), found("open", "Renamed")]).is_empty());
        assert_eq!(gates.grants()[1].permission.names(), "Renamed");
        let closed = gates.keep_current(&asked, &[None, found("open", "Renamed")]);
        assert_eq!((closed.len(), closed[0].permission.gate, gates.grants().len()), (1, Gate::RunReport, 1));
    }

    #[test]
    fn settings_are_let_through_one_by_one_and_keep_their_own_time() {
        let start = Moment::now();
        let mut gates = Gates::default();
        gates.open(&settings(&["a", "b"]), start, at(start));
        assert!(gates.cover(&settings(&["b"]), at(start)).0);
        assert!(!gates.cover(&settings(&["a", "c"]), at(start)).0);
        gates.open(&settings(&["a", "c"]), after(start, 200), at(after(start, 200)));
        assert_eq!(gates.grants()[1].permission.subjects.len(), 1, "only what was not let through already");
        assert!(gates.cover(&settings(&["a", "b", "c"]), at(after(start, 299))).0);
        assert!(!gates.cover(&settings(&["a"]), at(after(start, 300))).0);
        assert!(gates.cover(&settings(&["c"]), at(after(start, 300))).0);
    }

    #[test]
    fn a_gate_whose_time_already_passed_is_not_opened_and_closing_takes_only_what_is_named() {
        let start = Moment::now();
        let mut gates = Gates::default();
        assert_eq!(gates.open(&layout(1), start, at(after(start, 601))), None);
        let first = gates.open(&layout(1), start, at(start)).unwrap();
        gates.open(&layout(2), start, at(start));
        assert_eq!(gates.close(&[first]).len(), 1);
        assert!(!gates.cover(&layout(1), at(start)).0 && gates.cover(&layout(2), at(start)).0);
        assert_eq!(gates.clear().len(), 1);
        assert!(!gates.cover(&layout(2), at(start)).0);
    }

    #[test]
    fn viewing_data_lasts_two_minutes_and_is_asked_for_in_its_own_words() {
        assert_eq!(Gate::ViewData.minutes(), 2);
        assert_eq!(Gate::ViewData.lasts(), Duration::from_secs(120));
        assert_eq!(Gate::ViewData.ticked_text(), "Allow the agent to view data returned by the queries");
        assert_eq!(Gate::ReportEdits.ticked_text(), "Allow editing this report for the next 5 minutes");
        assert_eq!(Gate::PageLayout.ticked_text(), "Allow editing this report for the next 10 minutes");
        assert_eq!(Gate::QueryEdits.ticked_text(), Gate::PageLayout.ticked_text().replace("10", "3"));
    }
}
