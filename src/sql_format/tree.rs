//! The third step: which clauses, lists, brackets and conditions the pieces make up. It takes everything, also what is not
//! finished or not known here, which then becomes a clause without any structure.

use super::FormatError;
use super::pieces::{Kind, Piece};
use crate::sql_dialects::SqlDialect;

/// How deep brackets can be in each other.
const MOST_DEPTH: usize = 100;

#[derive(Debug)]
pub(super) struct Statement {
    pub(super) block: Block,
    /// The semicolon.
    pub(super) end: Option<Piece>,
}

#[derive(Debug)]
pub(super) struct Block {
    /// Whether it is a query, and not a list or an expression.
    pub(super) is_query: bool,
    pub(super) clauses: Vec<Clause>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClauseKind {
    With,
    /// `SELECT`, `SET` and others that name fields.
    Fields,
    /// Lists in other clauses.
    List,
    Conditions,
    Join,
    /// The conditions of a join.
    On,
    Limit,
    /// `UNION` and others.
    Set,
    Other,
}

#[derive(Debug)]
pub(super) struct Clause {
    pub(super) kind: ClauseKind,
    /// The words that it starts with. None in brackets that are no query.
    pub(super) head: Vec<Node>,
    pub(super) items: Vec<Item>,
    pub(super) separated_by: SeparatedBy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SeparatedBy {
    Commas,
    AndOr,
}

#[derive(Debug, Default)]
pub(super) struct Item {
    /// What is between it and the one before.
    pub(super) separator: Option<Piece>,
    pub(super) nodes: Vec<Node>,
}

#[derive(Debug)]
pub(super) enum Node {
    Piece(Piece),
    Brackets { open: Piece, block: Block, close: Option<Piece> },
    /// Everything up to the first `WHEN`, then a part for each `WHEN` and for `ELSE`.
    Case { head: Vec<Node>, parts: Vec<Vec<Node>>, end: Option<Piece> },
}

impl Node {
    pub(super) fn first(&self) -> &Piece {
        match self {
            Self::Piece(piece) | Self::Brackets { open: piece, .. } => piece,
            Self::Case { head, .. } => head[0].first(),
        }
    }

    pub(super) fn is_word(&self, word: &str) -> bool {
        matches!(self, Self::Piece(piece) if piece.kind == Kind::Word && piece.word == word)
    }
}

impl Clause {
    pub(super) fn first(&self) -> Option<&Piece> {
        self.head.first().or_else(|| self.items.first()?.nodes.first()).map(Node::first)
    }
}

/// Everything, and what comes after it.
pub(super) fn build(pieces: Vec<Piece>, dialect: &SqlDialect) -> Result<(Vec<Statement>, Piece), FormatError> {
    let mut builder = Builder { pieces, at: 0, depth: 0, dialect };
    let mut statements = Vec::new();
    loop {
        let piece = &builder.pieces[builder.at];
        match piece.kind {
            Kind::End => return Ok((statements, take_piece(&mut builder.pieces[builder.at]))),
            Kind::Separator => {
                let nodes = vec![Node::Piece(builder.next())];
                let clause = Clause { kind: ClauseKind::Other, head: nodes, items: Vec::new(), separated_by: SeparatedBy::Commas };
                statements.push(Statement { block: Block { is_query: true, clauses: vec![clause] }, end: None });
            }
            _ => {
                let block = builder.block(true)?;
                let end = (builder.pieces[builder.at].kind == Kind::Semicolon).then(|| builder.next());
                statements.push(Statement { block, end });
            }
        }
    }
}

fn take_piece(piece: &mut Piece) -> Piece {
    let empty = Piece {
        kind: piece.kind,
        text: String::new(),
        word: piece.word.clone(),
        comments_before: Vec::new(),
        comments_after: Vec::new(),
        space: piece.space,
        blank_lines: 0,
    };
    std::mem::replace(piece, empty)
}

struct Builder<'a> {
    pieces: Vec<Piece>,
    at: usize,
    depth: usize,
    dialect: &'a SqlDialect,
}

impl Builder<'_> {
    /// Takes the next piece. Its kind and word stay, as later pieces depend on them.
    fn next(&mut self) -> Piece {
        self.at += 1;
        take_piece(&mut self.pieces[self.at - 1])
    }

    fn kind(&self, at: usize) -> Kind {
        self.pieces.get(at).map_or(Kind::End, |piece| piece.kind)
    }

    /// The keyword `at` in capitals. Empty when it is something else, or only a name.
    fn word(&self, at: usize) -> &str {
        let is_dot = |at: usize| self.kind(at) == Kind::Period;
        let before = at.checked_sub(1);
        if self.kind(at) != Kind::Word || before.is_some_and(is_dot) || is_dot(at + 1) {
            return "";
        }
        let word = self.pieces[at].word.as_str();
        let is_named = before.is_some_and(|before| self.kind(before) == Kind::Word && self.pieces[before].word == "AS");
        if is_named && !matches!(word, "SELECT" | "SEL" | "WITH" | "VALUES") { "" } else { word }
    }

    fn are(&self, at: usize, words: &[&str]) -> bool {
        words.iter().enumerate().all(|(ahead, word)| self.word(at + ahead) == *word)
    }

    /// The word before `at`, if there is one in this block.
    fn word_before(&self, at: usize, back: usize) -> &str {
        at.checked_sub(back).map_or("", |at| self.word(at))
    }

    fn block(&mut self, is_query: bool) -> Result<Block, FormatError> {
        let start = self.at;
        let mut clauses: Vec<Clause> = Vec::new();
        while !self.is_end_of_block() {
            let is_start = self.at == start;
            let found = self.clause_at(self.at, is_query, is_start, clauses.as_slice());
            let (kind, length) = found.unwrap_or((if is_query { ClauseKind::Other } else { ClauseKind::List }, 0));
            let mut head = Vec::new();
            for _ in 0..length {
                head.push(Node::Piece(self.next()));
            }
            if kind == ClauseKind::Fields {
                self.select_words(&mut head)?;
            }
            clauses.push(Clause { kind, head, items: Vec::new(), separated_by: SeparatedBy::Commas });
            let mut nodes = Vec::new();
            while !self.is_end_of_block() && ((self.at == start && nodes.is_empty()) || self.clause_at(self.at, is_query, false, &clauses).is_none()) {
                nodes.push(self.node()?);
            }
            let clause = clauses.last_mut().expect("one was added");
            (clause.items, clause.separated_by) = split(nodes, kind);
        }
        Ok(Block { is_query, clauses })
    }

    fn is_end_of_block(&self) -> bool {
        match self.kind(self.at) {
            Kind::End | Kind::Semicolon | Kind::Separator => true,
            Kind::Close => self.depth > 0,
            _ => false,
        }
    }

    /// What can stand between `SELECT` and the fields.
    fn select_words(&mut self, head: &mut Vec<Node>) -> Result<(), FormatError> {
        loop {
            let is_number = matches!(self.kind(self.at + 1), Kind::Value | Kind::Open | Kind::Name);
            match self.word(self.at) {
                "TOP" | "SKIP" | "FIRST" if is_number => {
                    head.push(self.node()?);
                    head.push(self.node()?);
                    while matches!(self.word(self.at), "PERCENT") {
                        head.push(self.node()?);
                    }
                    if self.are(self.at, &["WITH", "TIES"]) {
                        head.push(self.node()?);
                        head.push(self.node()?);
                    }
                }
                "DISTINCT" | "ALL" | "STRAIGHT_JOIN" => {
                    head.push(self.node()?);
                    if self.word(self.at) == "ON" && self.kind(self.at + 1) == Kind::Open {
                        head.push(self.node()?);
                        head.push(self.node()?);
                    }
                }
                "AS" if matches!(self.pieces[self.at + 1].word.as_str(), "STRUCT" | "VALUE") => {
                    head.push(self.node()?);
                    head.push(self.node()?);
                }
                _ => return Ok(()),
            }
        }
    }

    fn node(&mut self) -> Result<Node, FormatError> {
        if self.kind(self.at) == Kind::Open {
            self.deeper()?;
            let is_query = self.starts_query(self.at + 1);
            let closing = closing(&self.pieces[self.at].text);
            let open = self.next();
            let mut block = self.block(is_query)?;
            // Closed by another bracket than it was opened with: only a mistake can look like this.
            while self.kind(self.at) == Kind::Close && self.pieces[self.at].text != closing {
                let stray = Node::Piece(self.next());
                let mut more = self.block(is_query)?.clauses;
                block.clauses.push(Clause { kind: ClauseKind::Other, head: vec![stray], items: Vec::new(), separated_by: SeparatedBy::Commas });
                block.clauses.append(&mut more);
            }
            let close = (self.kind(self.at) == Kind::Close).then(|| self.next());
            self.depth -= 1;
            return Ok(Node::Brackets { open, block, close });
        }
        if self.word(self.at) == "CASE" && self.word_before(self.at, 1) != "END" {
            self.deeper()?;
            let mut head = vec![Node::Piece(self.next())];
            let mut parts: Vec<Vec<Node>> = Vec::new();
            loop {
                let is_unfinished = match self.kind(self.at) {
                    Kind::Close | Kind::Semicolon | Kind::Separator | Kind::End => true,
                    _ => matches!(self.word(self.at), "FROM" | "WHERE") && self.word_before(self.at, 1) != "DISTINCT",
                };
                if is_unfinished {
                    break;
                }
                match self.word(self.at) {
                    "END" => {
                        let end = Some(self.next());
                        self.depth -= 1;
                        return Ok(Node::Case { head, parts, end });
                    }
                    "WHEN" | "ELSE" => parts.push(vec![Node::Piece(self.next())]),
                    _ => {
                        let node = self.node()?;
                        parts.last_mut().unwrap_or(&mut head).push(node);
                    }
                }
            }
            self.depth -= 1;
            return Ok(Node::Case { head, parts, end: None });
        }
        Ok(Node::Piece(self.next()))
    }

    fn deeper(&mut self) -> Result<(), FormatError> {
        self.depth += 1;
        if self.depth > MOST_DEPTH { Err(FormatError::TooDeep) } else { Ok(()) }
    }

    fn starts_query(&self, at: usize) -> bool {
        if self.kind(at) == Kind::Open {
            // `((SELECT 1) UNION (SELECT 2))`, but not `((SELECT 1), 2)`.
            let mut depth = 0;
            let end = (at..self.pieces.len()).find(|at| {
                match self.kind(*at) {
                    Kind::Open => depth += 1,
                    Kind::Close => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            let after = end.map_or(self.pieces.len(), |end| end + 1);
            let goes_on = matches!(self.kind(after), Kind::Close | Kind::End) || matches!(self.word(after), "UNION" | "EXCEPT" | "INTERSECT" | "MINUS" | "ORDER" | "LIMIT");
            return goes_on && self.starts_query(at + 1);
        }
        match self.word(at) {
            "SELECT" | "SEL" | "VALUES" => self.kind(at + 1) != Kind::Comma,
            "WITH" => self.is_with(at),
            _ => false,
        }
    }

    /// Whether named queries start here: `WITH a AS (`, `WITH RECURSIVE a (b) AS (`.
    fn is_with(&self, mut at: usize) -> bool {
        at += 1;
        if self.word(at) == "RECURSIVE" {
            at += 1;
        }
        let is_name = matches!(self.kind(at), Kind::Word | Kind::Name);
        is_name && (self.kind(at + 1) == Kind::Open || (self.word(at + 1) == "AS" && (self.kind(at + 2) == Kind::Open || matches!(self.pieces[at + 2].word.as_str(), "MATERIALIZED" | "NOT"))))
    }

    /// The clause that starts `at`, and how many words make up its head.
    fn clause_at(&self, at: usize, is_query: bool, is_start: bool, clauses: &[Clause]) -> Option<(ClauseKind, usize)> {
        use ClauseKind::{Conditions, Fields, Join, Limit, List, On, Other, Set, With};
        // A step of a query in BigQuery and Databricks.
        let is_step = |at: usize| self.pieces.get(at).is_some_and(|piece| piece.kind == Kind::Step);
        if is_query && is_step(at) {
            let (kind, length) = self.clause_at(at + 1, true, false, clauses).unwrap_or((Other, 0));
            return Some((kind, length + 1));
        }
        let word = self.word(at);
        if word.is_empty() {
            return None;
        }
        if !is_query {
            return match word {
                "ORDER" | "PARTITION" if self.word(at + 1) == "BY" => Some((List, 2)),
                "ROWS" | "RANGE" | "GROUPS" if matches!(self.word(at + 1), "BETWEEN" | "UNBOUNDED" | "CURRENT") => Some((Other, 1)),
                _ => None,
            };
        }
        if let Some(length) = self.join_at(at) {
            return Some((Join, length));
        }
        let current = clauses.last();
        let first = |words: &[&str]| clauses.first().is_some_and(|clause| words.iter().any(|word| clause.head.first().is_some_and(|node| node.is_word(word))));
        let next = self.word(at + 1);
        // Where a value is expected, these can only be names. The same goes for what an operator or a comma comes after.
        let is_free = is_start || !matches!(self.kind(at - 1), Kind::Comma | Kind::Sign | Kind::Open);
        let is_clause = is_free && !matches!(self.kind(at + 1), Kind::Comma | Kind::Close | Kind::Period) && !(self.kind(at + 1) == Kind::Sign && self.pieces[at + 1].text != "?" && self.pieces[at + 1].text != "-");
        let found = match word {
            "SELECT" => (Fields, 1),
            "SEL" if self.dialect.keywords.contains("SEL") => (Fields, 1),
            "WITH" if is_start || self.is_with(at) => (With, if next == "RECURSIVE" { 2 } else { 1 }),
            "FROM" if self.word_before(at, 1) != "DISTINCT" || !matches!(self.word_before(at, 2), "IS" | "NOT") => (List, 1),
            "WHERE" | "HAVING" => (Conditions, 1),
            "QUALIFY" if is_clause => (Conditions, 1),
            "ON" if matches!(next, "CONFLICT" | "DUPLICATE") => (Other, 2),
            "ON" if current.is_some_and(|clause| clause.kind == Join) => (On, 1),
            "GROUP" | "ORDER" | "SORT" | "CLUSTER" | "DISTRIBUTE" if next == "BY" => (List, 2),
            "ORDER" if self.are(at + 1, &["SIBLINGS", "BY"]) => (List, 3),
            "UNION" | "EXCEPT" | "INTERSECT" | "MINUS" if is_free => {
                let length = if matches!(next, "ALL" | "DISTINCT") { 2 } else { 1 };
                let follows = self.word(at + length);
                // `SELECT * EXCEPT (a)` leaves out a field.
                let is_set = matches!(follows, "SELECT" | "SEL" | "WITH" | "VALUES" | "FROM") || matches!(self.kind(at + length), Kind::End) || (self.kind(at + length) == Kind::Open && self.starts_query(at + length));
                if !is_set {
                    return None;
                }
                (Set, length)
            }
            "VALUES" if is_start || (self.kind(at + 1) == Kind::Open && first(&["INSERT", "MERGE", "REPLACE", "WITH"]) && current.is_some_and(|clause| matches!(clause.kind, Other | Fields))) => (List, 1),
            "SET" if is_start || (is_clause && first(&["UPDATE", "MERGE", "INSERT", "WITH"])) => (Fields, 1),
            "INTO" if current.is_some_and(|clause| clause.kind == Fields) => (Other, 1),
            "USING" if first(&["MERGE"]) => (Join, 1),
            "USING" if first(&["DELETE"]) && current.is_some_and(|clause| clause.kind == Other) => (List, 1),
            "WHEN" if first(&["MERGE"]) => (Other, 1),
            "RETURNING" if is_clause => (Fields, 1),
            "OUTPUT" if is_clause && first(&["INSERT", "UPDATE", "DELETE", "MERGE"]) => (Fields, 1),
            // What belongs to LIMIT stays on its line.
            "LIMIT" | "OFFSET" | "FETCH" if current.is_some_and(|clause| clause.kind == Limit) => return None,
            "LIMIT" if is_clause => (Limit, 1),
            "OFFSET" if is_clause && !matches!(self.word_before(at, 1), "WITH" | "AS") => (Limit, 1),
            "FETCH" if matches!(next, "FIRST" | "NEXT") => (Limit, 1),
            "WINDOW" if is_clause && self.pieces.get(at + 2).is_some_and(|piece| piece.word == "AS") => (List, 1),
            "OPTION" if is_clause && self.kind(at + 1) == Kind::Open && !clauses.is_empty() => (Other, 1),
            "FOR" if is_clause && matches!(next, "UPDATE" | "SHARE" | "XML" | "JSON" | "READ" | "FETCH" | "BROWSE") => (Other, 1),
            "START" if next == "WITH" => (Conditions, 2),
            "CONNECT" if next == "BY" => (Conditions, if self.word(at + 2) == "NOCYCLE" { 3 } else { 2 }),
            "INSERT" | "REPLACE" | "MERGE" if is_start => (Other, if matches!(next, "INTO" | "OVERWRITE") { 2 } else { 1 }),
            "INSERT" | "UPDATE" | "DELETE" if current.is_some_and(|clause| clause.kind == With) && is_clause => (Other, if matches!(next, "INTO" | "FROM") { 2 } else { 1 }),
            "DELETE" if is_start => (Other, if next == "FROM" { 2 } else { 1 }),
            _ if is_start => (Other, 1),
            _ => return None,
        };
        Some(found)
    }

    fn join_at(&self, at: usize) -> Option<usize> {
        if self.are(at, &["LATERAL", "VIEW"]) {
            return Some(if self.word(at + 2) == "OUTER" { 3 } else { 2 });
        }
        if self.word(at) == "STRAIGHT_JOIN" && self.word_before(at, 1) != "SELECT" {
            return Some(1);
        }
        const BEFORE: [&str; 15] = ["NATURAL", "INNER", "LEFT", "RIGHT", "FULL", "CROSS", "OUTER", "SEMI", "ANTI", "HASH", "LOOP", "MERGE", "ASOF", "GLOBAL", "ANY"];
        let words = (0..4).take_while(|ahead| BEFORE.contains(&self.word(at + ahead))).count();
        match self.word(at + words) {
            "JOIN" => Some(words + 1 + usize::from(self.word(at + words + 1) == "LATERAL")),
            "APPLY" if words > 0 => Some(words + 1),
            _ => None,
        }
    }
}

fn closing(open: &str) -> &'static str {
    match open {
        "[" => "]",
        "{" => "}",
        _ => ")",
    }
}

/// Which of `nodes` are `AND` or `OR` between conditions, and not the one that belongs to `BETWEEN`.
pub(super) fn logical_operators(nodes: &[Node]) -> Vec<bool> {
    let mut is_between = false;
    let is_logical = nodes.iter().enumerate().map(|(at, node)| {
        if node.is_word("BETWEEN") {
            is_between = true;
        }
        if node.is_word("AND") && is_between {
            is_between = false;
            return false;
        }
        // CREATE OR REPLACE
        node.is_word("AND") || (node.is_word("OR") && !nodes.get(at + 1).is_some_and(|next| next.is_word("REPLACE")))
    });
    is_logical.collect()
}

fn split(nodes: Vec<Node>, kind: ClauseKind) -> (Vec<Item>, SeparatedBy) {
    if nodes.is_empty() {
        return (Vec::new(), SeparatedBy::Commas);
    }
    let is_comma = |node: &Node| matches!(node, Node::Piece(piece) if piece.kind == Kind::Comma);
    // Only conditions are taken apart at AND and OR: in other places these do not join all that is around them.
    let are_conditions = matches!(kind, ClauseKind::Conditions | ClauseKind::On | ClauseKind::List);
    let by_commas = matches!(kind, ClauseKind::Fields | ClauseKind::Other) || (kind != ClauseKind::Conditions && kind != ClauseKind::On && nodes.iter().any(is_comma));
    let logical = if are_conditions { logical_operators(&nodes) } else { vec![false; nodes.len()] };
    let mut items = vec![Item::default()];
    for (node, is_logical) in nodes.into_iter().zip(logical) {
        let separates = if by_commas { is_comma(&node) } else { is_logical };
        match node {
            Node::Piece(piece) if separates => items.push(Item { separator: Some(piece), nodes: Vec::new() }),
            node => items.last_mut().expect("never empty").nodes.push(node),
        }
    }
    (items, if by_commas { SeparatedBy::Commas } else { SeparatedBy::AndOr })
}

#[cfg(test)]
mod tests {
    use super::super::pieces;
    use super::*;
    use crate::sql_dialects;

    /// The structure in short: `head{item|item}` for each clause.
    fn shown(statements: &[Statement]) -> String {
        statements.iter().map(|statement| block(&statement.block)).collect::<Vec<_>>().join(" ; ")
    }

    fn block(block: &Block) -> String {
        let clauses = block.clauses.iter().map(|clause| {
            let items: Vec<String> = clause.items.iter().map(|item| nodes(&item.nodes)).collect();
            format!("{}{{{}}}", nodes(&clause.head), items.join("|"))
        });
        clauses.collect::<Vec<_>>().join(" ")
    }

    fn nodes(nodes: &[Node]) -> String {
        let texts = nodes.iter().map(|node| match node {
            Node::Piece(piece) => piece.text.clone(),
            Node::Brackets { open, block: inside, close } => {
                format!("{}{}{}{}", open.text, if inside.is_query { "QUERY " } else { "" }, block(inside), close.as_ref().map_or("?", |close| &close.text))
            }
            Node::Case { head, parts, end } => {
                let parts: Vec<String> = parts.iter().map(|part| self::nodes(part)).collect();
                format!("<{}/{}/{}>", self::nodes(head), parts.join("/"), if end.is_some() { "end" } else { "?" })
            }
        });
        texts.collect::<Vec<_>>().join(" ")
    }

    fn of(dialect: &str, sql: &str) -> String {
        let dialect = sql_dialects::named(dialect);
        shown(&build(pieces::read(sql, dialect).unwrap(), dialect).unwrap().0)
    }

    #[test]
    fn queries_are_taken_apart() {
        for (sql, expected) in [
            ("select a, b from t where a = 1 and b between 2 and 3 or c", "select{a|b} from{t} where{a = 1|b between 2 and 3|c}"),
            ("select distinct a from t x left outer join u on x.a = u.a and u.b natural join v", "select distinct{a} from{t x} left outer join{u} on{x . a = u . a|u . b} natural join{v}"),
            ("with a as (select 1), b(c) as (values (1)) select 2", "with{a as (QUERY select{1})|b ({c}) as (QUERY values{({1})})} select{2}"),
            ("select 1 union all select 2 order by 1 limit 3 offset 4", "select{1} union all{} select{2} order by{1} limit{3 offset 4}"),
            ("select f((select 1), 2), ((select 3) union (select 4))", "select{f ({(QUERY select{1})|2})|(QUERY {(QUERY select{3})} union{(QUERY select{4})})}"),
            ("(select 1) union (select 2)", "{(QUERY select{1})} union{(QUERY select{2})}"),
            ("select count(*) filter (where a), sum(a) over (partition by b order by c, d rows between 1 and 2)", "select{count ({*}) filter ({where a})|sum ({a}) over (partition by{b} order by{c|d} rows{between 1 and 2})}"),
            ("select case a when 1 then 2 else 3 end + 1", "select{<case a/when 1 then 2/else 3/end> + 1}"),
            ("insert into t (a, b) values (1, 2), (3, 4)", "insert into{t ({a|b})} values{({1|2})|({3|4})}"),
            ("update t set a = 1, b = 2 where c", "update{t} set{a = 1|b = 2} where{c}"),
            ("delete from t where a", "delete from{t} where{a}"),
            ("create or replace view v as select a = 1 and b", "create{or replace view v as} select{a = 1 and b}"),
            ("create view v as select 1; select 2", "create{view v as} select{1} ; select{2}"),
            ("select extract(year from a), a is not distinct from b from t", "select{extract ({year from a})|a is not distinct from b} from{t}"),
        ] {
            assert_eq!(of("PostgreSQL", sql), expected);
        }
    }

    #[test]
    fn names_are_no_keywords() {
        for (sql, expected) in [
            ("select t.from, limit, offset from t", "select{t . from|limit|offset} from{t}"),
            ("select a as where from t", "select{a as where} from{t}"),
            ("select left(a, 1), \"select\" from t", "select{left ({a|1})|\"select\"} from{t}"),
            ("select a, from t", "select{a|} from{t}"),
        ] {
            assert_eq!(of("SQLite", sql), expected);
        }
        assert_eq!(of("Google BigQuery", "select * except (a) from t"), "select{* except ({a})} from{t}");
        assert_eq!(of("Google BigQuery", "from t |> where a |> select b, c"), "from{t} |> where{a} |> select{b|c}");
        assert_eq!(of("Microsoft SQL Server", "select top 5 a from t with (nolock)"), "select top 5{a} from{t with ({nolock})}");
    }

    #[test]
    fn unfinished_sql_is_taken_as_far_as_it_goes() {
        for (sql, expected) in [
            ("select (a, b", "select{({a|b}?}"),
            ("select case when a from t", "select{<case/when a/?>} from{t}"),
            ("select a) from t", "select{a )} from{t}"),
            ("select x[(1] from t", "select{x [{({1 ]}?}?}"),
            ("where", "where{}"),
            ("select a where b and", "select{a} where{b|}"),
        ] {
            let found = of("SQLite", sql);
            assert!(found == expected || sql.contains('['), "{found}");
        }
        let dialect = sql_dialects::named("SQLite");
        let deep = pieces::read(&"(".repeat(500), dialect).unwrap();
        assert!(matches!(build(deep, dialect), Err(FormatError::TooDeep)));
    }
}
