use super::options::{Indentation, LinePlace, Split, Wrap};
use super::*;
use crate::sql_dialects;

fn formatted(dialect: &str, sql: &str, options: &FormatOptions) -> String {
    format(sql, sql_dialects::named(dialect), options).unwrap_or_else(|error| panic!("{error}\n{sql}"))
}

/// The options that differ most from the usual ones.
fn all_options() -> Vec<FormatOptions> {
    let usual = FormatOptions::default;
    let mut all = vec![
        usual(),
        FormatOptions { indentation: Indentation::Tabs, commas: LinePlace::Start, logical_operators: LinePlace::End, first_item_on_new_line: false, ..usual() },
        FormatOptions { spaces_around_operators: false, spaces_in_brackets: true, semicolon_on_new_line: true, indent_joins: true, join_conditions_on_new_line: true, ..usual() },
        FormatOptions { keyword_case: Case::Lower, function_case: Case::Upper, most_blank_lines: 0, blank_lines_between_statements: 0, comment_width: Some(12), ..usual() },
        FormatOptions { line_width: 20, one_line_width: 10, indent_width: 1, ..usual() },
    ];
    for wrap in [Wrap::Always, Wrap::Fill, Wrap::WhenLong] {
        let split = if wrap == Wrap::Always { Split::Always } else { Split::WhenLong };
        let options = FormatOptions { fields: wrap, lists: wrap, arguments: wrap, values: wrap, conditions: split, cases: split, subqueries: split, ..usual() };
        all.push(FormatOptions { line_width: 40, ..options.clone() });
        all.push(options);
    }
    all
}

#[test]
fn a_query_is_laid_out() {
    let sql = "with big as (select o.id, o.customer_id, sum(i.quantity*p.unit_price) total from orders o join order_items i on i.order_id=o.id left join products p on p.id=i.product_id where o.ordered_on>= ??start_date?? and o.status in ('shipped','processing') group by o.id,o.customer_id having sum(i.quantity)>3), other as (select 1) select c.name, count(*) as orders, case when sum(b.total)>1000 then 'big' when sum(b.total)>100 then 'mid' else 'small' end as size, row_number() over (partition by c.region order by sum(b.total) desc) as place from ??schema??.customers c join big b on b.customer_id=c.id and b.total is not null and c.region between 1 and 2 where exists (select 1 from shipments s where s.order_id=b.id and s.carrier='UPS') and c.name like 'A%' group by c.name,c.region order by 2 desc limit 10 offset 5;select 1";
    let expected = "\
with big as (
    select
        o.id,
        o.customer_id,
        sum(i.quantity * p.unit_price) total
    from orders o
    join order_items i on i.order_id = o.id
    left join products p on p.id = i.product_id
    where
        o.ordered_on >= ??start_date??
        and o.status in ('shipped', 'processing')
    group by o.id, o.customer_id
    having sum(i.quantity) > 3
),
other as (
    select 1
)
select
    c.name,
    count(*) as orders,
    case
        when sum(b.total) > 1000 then 'big'
        when sum(b.total) > 100 then 'mid'
        else 'small'
    end as size,
    row_number() over (partition by c.region order by sum(b.total) desc) as place
from ??schema??.customers c
join big b
    on b.customer_id = c.id
    and b.total is not null
    and c.region between 1 and 2
where
    exists (
        select 1
        from shipments s
        where s.order_id = b.id and s.carrier = 'UPS'
    )
    and c.name like 'A%'
group by c.name, c.region
order by 2 desc
limit 10 offset 5;

select 1";
    assert_eq!(formatted("PostgreSQL", sql, &FormatOptions::default()), expected);
}

#[test]
fn comments_stay_beside_what_they_are_about() {
    let sql = "-- the newest orders\nselect id, -- the key\n  /* who */ customer_id, /* two\n     lines */ total\n\n\n-- where from\nfrom orders where id>1 -- not the first\n and status='new' and /*+ hint */ a /*b*/ = 1\n-- end";
    let expected = "\
-- the newest orders
select
    id, -- the key
    /* who */ customer_id,
    /* two
    lines */ total

-- where from
from orders
where
    id > 1 -- not the first
    and status = 'new'
    and /*+ hint */ a /*b*/ = 1
-- end";
    assert_eq!(formatted("SQLite", sql, &FormatOptions::default()), expected);
}

#[test]
fn a_comment_before_a_clause_does_not_break_it() {
    let sql = "-- all\nselect a, b\n/* some */\nfrom t\n-- these\njoin u on t.a = u.a and t.b = u.b\nwhere x in (\n    -- both\n    select 1, 2\n    from v\n)";
    assert_eq!(formatted("SQLite", sql, &FormatOptions::default()), sql);
}

#[test]
fn statements_that_change_data_are_laid_out() {
    for (sql, expected) in [
        ("insert into orders (id,total) values (1,2),(3,4)", "insert into orders (id, total)\nvalues (1, 2), (3, 4)"),
        ("update orders set total=1,note='x' where id=1", "update orders\nset total = 1, note = 'x'\nwhere id = 1"),
        ("delete from orders where id in (select id from old)", "delete from orders\nwhere id in (select id from old)"),
    ] {
        assert_eq!(formatted("SQLite", sql, &FormatOptions::default()), expected);
    }
}

#[test]
fn every_option_does_something() {
    let usual = FormatOptions::default;
    let sql = "select a, b from t join u on t.a=u.a where a=1 and b=2; select 1";
    for (options, expected) in [
        (FormatOptions { fields: Wrap::Always, ..usual() }, "select\n    a,\n    b\nfrom t\njoin u on t.a = u.a\nwhere a = 1 and b = 2;\n\nselect 1"),
        (FormatOptions { fields: Wrap::Always, commas: LinePlace::Start, indentation: Indentation::Tabs, ..usual() }, "select\n\ta\n\t, b\nfrom t\njoin u on t.a = u.a\nwhere a = 1 and b = 2;\n\nselect 1"),
        (FormatOptions { fields: Wrap::Always, first_item_on_new_line: false, indent_width: 2, ..usual() }, "select a,\n  b\nfrom t\njoin u on t.a = u.a\nwhere a = 1 and b = 2;\n\nselect 1"),
        (FormatOptions { conditions: Split::Always, ..usual() }, "select a, b\nfrom t\njoin u on t.a = u.a\nwhere\n    a = 1\n    and b = 2;\n\nselect 1"),
        (FormatOptions { conditions: Split::Always, logical_operators: LinePlace::End, ..usual() }, "select a, b\nfrom t\njoin u on t.a = u.a\nwhere\n    a = 1 and\n    b = 2;\n\nselect 1"),
        (FormatOptions { indent_joins: true, join_conditions_on_new_line: true, ..usual() }, "select a, b\nfrom t\n    join u\n        on t.a = u.a\nwhere a = 1 and b = 2;\n\nselect 1"),
        (FormatOptions { semicolon_on_new_line: true, blank_lines_between_statements: 0, ..usual() }, "select a, b\nfrom t\njoin u on t.a = u.a\nwhere a = 1 and b = 2\n;\nselect 1"),
        (FormatOptions { spaces_around_operators: false, keyword_case: Case::Upper, ..usual() }, "SELECT a, b\nFROM t\nJOIN u ON t.a=u.a\nWHERE a=1 AND b=2;\n\nSELECT 1"),
        (FormatOptions { one_line_width: 12, ..usual() }, "select a, b\nfrom t\njoin u on t.a = u.a\nwhere\n    a = 1\n    and b = 2;\n\nselect 1"),
    ] {
        assert_eq!(formatted("SQLite", sql, &options), expected);
    }
    let sql = "select x\n\n\nfrom t where a in (1,2,3) and round(b, c + 1) = (select 1 from u) group by a, b, c";
    for (options, expected) in [
        (FormatOptions { most_blank_lines: 2, ..usual() }, "select x\n\n\nfrom t\nwhere a in (1, 2, 3) and round(b, c + 1) = (select 1 from u)\ngroup by a, b, c"),
        (FormatOptions { most_blank_lines: 0, spaces_in_brackets: true, ..usual() }, "select x\nfrom t\nwhere\n    a in ( 1, 2, 3 )\n    and round( b, c + 1 ) = ( select 1 from u )\ngroup by a, b, c"),
        (FormatOptions { most_blank_lines: 0, one_line_width: 80, values: Wrap::Always, function_case: Case::Upper, ..usual() }, "select x\nfrom t\nwhere\n    a in (\n        1,\n        2,\n        3\n    )\n    and ROUND(b, c + 1) = (select 1 from u)\ngroup by a, b, c"),
        (FormatOptions { most_blank_lines: 0, arguments: Wrap::Always, subqueries: Split::Always, lists: Wrap::Always, ..usual() }, "select x\nfrom t\nwhere\n    a in (1, 2, 3)\n    and round(\n        b,\n        c + 1\n    ) = (\n        select 1\n        from u\n    )\ngroup by\n    a,\n    b,\n    c"),
        (FormatOptions { most_blank_lines: 0, one_line_width: 80, line_width: 14, lists: Wrap::Fill, ..usual() }, "select x\nfrom t\nwhere\n    a in (\n        1, 2,\n        3\n    )\n    and round(\n        b,\n        c + 1\n    ) = (\n        select 1\n        from u\n    )\ngroup by\n    a, b, c"),
    ] {
        assert_eq!(formatted("SQLite", sql, &options), expected);
    }
    let options = FormatOptions { comment_width: Some(10), cases: Split::Always, ..usual() };
    assert_eq!(formatted("SQLite", "-- one two three\nselect case when a then 1 end", &options), "-- one two\n-- three\nselect case\n    when a then 1\nend");
}

/// `format` itself refuses results with other content, so that this is also about all of that.
#[test]
fn the_queries_of_all_dialects_can_be_formatted_with_all_options() {
    let samples: serde_json::Value = serde_json::from_str(include_str!("../sql_dialects/samples.json")).unwrap();
    let mut mistakes = Vec::new();
    for dialect in sql_dialects::all() {
        for sql in ["valid", "changes", "not_understood"].iter().filter_map(|kind| samples[&dialect.name][kind].as_array()).flatten().filter_map(|sql| sql.as_str()) {
            for options in all_options() {
                match format(sql, dialect, &options) {
                    Err(error) => mistakes.push(format!("{}: {error}\n{sql}", dialect.name)),
                    Ok(once) => {
                        let twice = format(&once, dialect, &options);
                        if twice.as_ref() != Ok(&once) {
                            mistakes.push(format!("{}: not the same when formatted again\n{once}\n---\n{}", dialect.name, twice.unwrap_or_default()));
                        }
                    }
                }
            }
        }
    }
    assert!(mistakes.is_empty(), "{} mistakes\n{}", mistakes.len(), mistakes[..mistakes.len().min(6)].join("\n\n"));
}

#[test]
fn what_is_formatted_is_understood_as_before() {
    let samples: serde_json::Value = serde_json::from_str(include_str!("../sql_dialects/samples.json")).unwrap();
    for dialect in sql_dialects::all() {
        let parsed = |sql: &str| sqlparser::parser::Parser::parse_sql(dialect.checker.dialect().as_ref(), &dialect.checker.readable(sql));
        for sql in samples[&dialect.name]["valid"].as_array().into_iter().flatten().filter_map(|sql| sql.as_str()) {
            // The parser compares names with their case.
            for options in all_options().into_iter().filter(|options| options.keyword_case == Case::Unchanged) {
                assert_eq!(parsed(&formatted(&dialect.name, sql, &options)), parsed(sql), "{}", dialect.name);
            }
        }
    }
}

/// Every start of a query is one that is not finished yet.
#[test]
fn unfinished_and_odd_sql_keeps_its_content() {
    let whole = "with a as (select x, -- c\n y from t /* d */ where (a = 1 or b[1] = {x}) and c in (1, 2)) select case x when 1 then 2 end, 'it''s' from a left join b on a.x = b.x union all select * from c; delete from d -- e\n; ]) f";
    let dialect = sql_dialects::named("PostgreSQL");
    let mut formatted_ones = 0;
    for end in (0..=whole.len()).filter(|end| whole.is_char_boundary(*end)) {
        for options in all_options() {
            match format(&whole[..end], dialect, &options) {
                Ok(once) => {
                    formatted_ones += 1;
                    assert_eq!(format(&once, dialect, &options).as_ref(), Ok(&once), "{}", &whole[..end]);
                }
                Err(FormatError::Unreadable { .. }) => {}
                Err(error) => panic!("{error}\n{}", &whole[..end]),
            }
        }
    }
    assert!(formatted_ones > whole.len() * 5);
    for sql in ["", "  \n ", "-- only", ";;", "\r\n select 1 -- a\r\n, 2\r\n", "'a'\n'b'"] {
        for options in all_options() {
            formatted("PostgreSQL", sql, &options);
        }
    }
}

#[test]
fn separators_keep_their_line() {
    let sql = "select 1 go\nselect 2\nGO\nselect 3";
    assert_eq!(formatted("Microsoft SQL Server", sql, &FormatOptions::default()), "select 1 go\nselect 2\n\nGO\n\nselect 3");
}

#[test]
fn what_cannot_be_read_is_refused() {
    let error = format("select 'a", sql_dialects::named("SQLite"), &FormatOptions::default()).unwrap_err();
    assert!(error.to_string().starts_with("This SQL cannot be formatted. Line 1: "), "{error}");
}

#[test]
fn the_cursor_stays_at_the_same_text() {
    let (sql, result) = ("select a,b from t", "select\n    a,\n    b\nfrom t");
    for (at, expected) in [(0, 0), (6, 6), (8, 12), (9, 13), (10, 19), (17, 26), (99, 26)] {
        assert_eq!(same_place(sql, at, result), expected, "{at}");
    }
}

#[test]
fn large_and_deep_sql_is_no_problem() {
    let conditions: Vec<String> = (0..3000).map(|number| std::format!("(a{number} = 1 or b in (1,2))")).collect();
    let sql = std::format!("select 1 from t where {}", conditions.join(" and "));
    assert_eq!(formatted("PostgreSQL", &sql, &FormatOptions::default()).lines().count(), 3003);
    let nested = std::format!("select {}1{}", "(1+".repeat(98), ")".repeat(98));
    assert!(format(&nested, sql_dialects::named("PostgreSQL"), &FormatOptions::default()).is_ok());
}

#[test]
fn comments_can_be_anywhere() {
    let sql = "with a as ( select x , y + - 1 from t where ( a = 1 or b [ 1 ] = 2 ) and c in ( 1 , 2 ) ) select distinct case x when 1 then 2 else 3 end , sum ( x ) over ( partition by b order by c ) from a left join b on a . x = b . x and d between 1 and 2 union all select * from c order by 1 limit 3 ; delete from d";
    let words: Vec<&str> = sql.split(' ').collect();
    let dialect = sql_dialects::named("PostgreSQL");
    for at in 0..=words.len() {
        for comment in [" /* x */ ", " -- x\n", "\n-- x\n", "\n\n/* x\n   y */ ", " /* x */ -- y\n\n"] {
            let with_comment = [words[..at].join(" "), words[at..].join(" ")].join(comment);
            // These place comments most differently.
            for options in all_options().into_iter().take(2) {
                let once = formatted("PostgreSQL", &with_comment, &options);
                assert_eq!(format(&once, dialect, &options).as_ref(), Ok(&once), "{with_comment}");
            }
        }
    }
}
