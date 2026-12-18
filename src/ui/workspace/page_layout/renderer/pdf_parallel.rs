//! Writing a PDF from several threads at once.
//!
//! A cairo PDF surface is one document, written a page at a time in order, so pages cannot be drawn on it
//! from several threads. Instead the pages are split into parts, each part is drawn into a document of its
//! own on a worker thread, and the documents are then joined, in order, into one.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lopdf::{Document, Object, ObjectId};

use crate::export::progress::{ExportStatus, ProgressSink};
use crate::render_pool::{OutputTarget, Priority, RenderPool, Submission};
use crate::locale_format::format_count;
use crate::ui::workspace::page_layout::renderer::cairo_draw::{PdfPageEvent, render_plan_pages_to_pdf_observed};
use crate::ui::workspace::page_layout::renderer::pdf::PdfExportError;
use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1;

/// The document a worker made of its pages, or why it could not.
type PartResult = Result<Vec<u8>, PdfExportError>;

/// The most threads that draw pages at once, so that an export leaves the rest of the machine to the user.
const MAX_WORKERS: usize = 8;

/// How many page sets are named while they are worked on; the others are counted.
const MAX_NAMED_PAGE_SETS: usize = 5;

fn error(message: impl std::fmt::Display) -> PdfExportError {
    PdfExportError { message: message.to_string() }
}

/// How many threads to draw with on this machine.
fn default_workers() -> usize {
    std::thread::available_parallelism().map_or(2, |count| count.get()).clamp(2, MAX_WORKERS)
}

/// How many pages go in each document that is drawn on its own: few enough documents that the fonts, which
/// every one of them carries a copy of, do not add much to the file, and enough of them that the threads are
/// kept busy when some pages take longer than others.
fn pages_per_part(pages: usize, workers: usize) -> usize {
    let parts = pages.min(workers * 3).max(1);
    pages.div_ceil(parts).max(1)
}

/// What an export of page sets tells the window: how far along the whole is, and how far each page set being
/// worked on is.
struct PdfProgress {
    sink: ProgressSink,
    state: Mutex<PdfProgressState>,
}

struct PdfProgressState {
    sets: Vec<SetProgress>,
    /// The page set of each sheet of the plan.
    set_of_sheet: Vec<Option<usize>>,
    total: usize,
    done: usize,
}

struct SetProgress {
    name: String,
    total: usize,
    started: usize,
    done: usize,
}

impl PdfProgress {
    fn new(plan: &PageRenderPlanV1, selected: &[usize], sink: ProgressSink) -> Self {
        let page_sets = plan.page_sets();
        let mut set_of_sheet = vec![None; plan.pages.len()];
        for (set, pages) in page_sets.iter().enumerate() {
            let sheets: usize = pages.row_sheets.iter().sum();
            for sheet in pages.first_sheet..pages.first_sheet + sheets {
                if let Some(slot) = set_of_sheet.get_mut(sheet) {
                    *slot = Some(set);
                }
            }
        }
        let mut sets: Vec<SetProgress> = page_sets.iter().map(|pages| SetProgress { name: pages.name.clone(), total: 0, started: 0, done: 0 }).collect();
        for sheet in selected {
            if let Some(Some(set)) = set_of_sheet.get(*sheet) {
                sets[*set].total += 1;
            }
        }
        Self { sink, state: Mutex::new(PdfProgressState { sets, set_of_sheet, total: selected.len(), done: 0 }) }
    }

    /// Takes in what happened to a page and tells the window.
    fn event(&self, event: PdfPageEvent) {
        let Ok(mut state) = self.state.lock() else { return };
        let (sheet, finished) = match event {
            PdfPageEvent::Started(sheet) => (sheet, false),
            PdfPageEvent::Finished(sheet) => (sheet, true),
        };
        if let Some(Some(set)) = state.set_of_sheet.get(sheet).copied() {
            if finished {
                state.sets[set].done += 1;
            } else {
                state.sets[set].started += 1;
            }
        }
        if finished {
            state.done += 1;
        }
        if self.sink.is_listening() {
            self.sink.report(state.status());
        }
    }
}

impl PdfProgressState {
    /// The lines to show: the total, and each page set that has been begun and is not finished.
    fn status(&self) -> ExportStatus {
        let mut lines = vec![format!("Total progress: {} of {} pages", format_count(self.done), format_count(self.total))];
        let working: Vec<&SetProgress> = self.sets.iter().filter(|set| set.started > 0 && set.done < set.total).collect();
        for set in working.iter().take(MAX_NAMED_PAGE_SETS) {
            lines.push(format!("{}: {} of {} {}", set.name, format_count(set.done), format_count(set.total), if set.total == 1 { "page" } else { "pages" }));
        }
        // Many threads can be at work on as many page sets, and the card should not grow with them.
        if working.len() > MAX_NAMED_PAGE_SETS {
            lines.push(format!("and {} more…", working.len() - MAX_NAMED_PAGE_SETS));
        }
        ExportStatus { lines }
    }
}

/// Renders the selected zero-based pages of a plan into one PDF, drawing them on several threads at once and
/// telling `progress` how it is going. `None` selects every page.
pub(crate) fn render_plan_pages_to_pdf_parallel(
    plan: &PageRenderPlanV1,
    page_indexes: Option<&[usize]>,
    progress: &ProgressSink,
) -> Result<Vec<u8>, PdfExportError> {
    render_plan_pages_to_pdf_timed(plan, page_indexes, progress).map(|(bytes, _)| bytes)
}

/// Where the time went while pages were drawn into one PDF.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PdfTimings {
    /// How long drawing the pages took, from start to the last part being done.
    pub(crate) render: Duration,
    /// How long joining the parts took. Nothing when the pages were drawn as one part.
    pub(crate) merge: Duration,
    /// How many parts the pages were divided into.
    pub(crate) parts: usize,
    /// How many threads drew them.
    pub(crate) workers: usize,
}

/// The same, also saying where the time went.
pub(crate) fn render_plan_pages_to_pdf_timed(
    plan: &PageRenderPlanV1,
    page_indexes: Option<&[usize]>,
    progress: &ProgressSink,
) -> Result<(Vec<u8>, PdfTimings), PdfExportError> {
    render_timed(plan, page_indexes, default_workers(), None, progress)
}

/// The same with the number of threads, and optionally the number of pages in each part, given.
#[cfg_attr(not(test), allow(dead_code))]
fn render_with(
    plan: &PageRenderPlanV1,
    page_indexes: Option<&[usize]>,
    workers: usize,
    part_size: Option<usize>,
    sink: &ProgressSink,
) -> Result<Vec<u8>, PdfExportError> {
    render_timed(plan, page_indexes, workers, part_size, sink).map(|(bytes, _)| bytes)
}

/// One part of a PDF: the pages drawn into a document of its own, which is joined with the others afterwards.
struct PdfPart {
    index: usize,
    plan: Arc<PageRenderPlanV1>,
    pages: Vec<usize>,
    progress: Arc<PdfProgress>,
    sink: ProgressSink,
}

/// Draws one part into its document. The part is not begun once the export has been told to stop.
fn draw_part(part: PdfPart) -> (usize, PartResult) {
    if part.sink.is_cancelled() {
        return (part.index, Err(error(crate::export::progress::CANCELLED_MESSAGE)));
    }
    let observe = |event: PdfPageEvent| part.progress.event(event);
    let stop = || part.sink.is_cancelled();
    (part.index, render_plan_pages_to_pdf_observed(&part.plan, Some(&part.pages), &observe, &stop))
}

/// The function each PDF worker runs its parts with.
fn pdf_part_factory() -> impl Fn(OutputTarget) -> Box<dyn FnMut(PdfPart) -> (usize, PartResult) + Send> + Send + Sync + 'static {
    |_| Box::new(draw_part as fn(PdfPart) -> (usize, PartResult))
}

/// [`render_with`], also saying where the time went. The parts are drawn by the render pool, which starts as many
/// workers as the parts, the processors and the free memory allow, up to `workers`.
fn render_timed(
    plan: &PageRenderPlanV1,
    page_indexes: Option<&[usize]>,
    workers: usize,
    part_size: Option<usize>,
    sink: &ProgressSink,
) -> Result<(Vec<u8>, PdfTimings), PdfExportError> {
    let started = Instant::now();
    let selected: Vec<usize> = match page_indexes {
        None => (0..plan.pages.len()).collect(),
        Some(indexes) => indexes.iter().copied().filter(|index| *index < plan.pages.len()).collect(),
    };
    let progress = Arc::new(PdfProgress::new(plan, &selected, sink.clone()));
    if sink.is_listening() {
        progress.sink.report(progress.state.lock().map(|state| state.status()).unwrap_or_default());
    }
    let per_part = part_size.unwrap_or_else(|| pages_per_part(selected.len(), workers));
    let parts: Vec<Vec<usize>> = selected.chunks(per_part.max(1)).map(<[usize]>::to_vec).collect();
    // One part is drawn as it always was, and so is nothing, which is an error to report.
    if parts.len() <= 1 || workers <= 1 {
        let observe = |event: PdfPageEvent| progress.event(event);
        let stop = || sink.is_cancelled();
        let bytes = render_plan_pages_to_pdf_observed(plan, page_indexes, &observe, &stop)?;
        let timings = PdfTimings { render: started.elapsed(), merge: Duration::ZERO, parts: 1, workers: 1 };
        return Ok((bytes, timings));
    }

    // The pool is told how many processors there are, so that it runs no more than `workers` at once.
    let mut pool = RenderPool::with_processors(pdf_part_factory(), workers + 1);
    let plan = Arc::new(plan.clone());
    for (index, pages) in parts.iter().enumerate() {
        pool.submit(Submission {
            target: OutputTarget::Pdf,
            priority: Priority::Background,
            cancel: None,
            task: PdfPart {
                index,
                plan: plan.clone(),
                pages: pages.clone(),
                progress: progress.clone(),
                sink: sink.clone(),
            },
        });
    }
    let mut finished: Vec<Option<PartResult>> = (0..parts.len()).map(|_| None).collect();
    let mut received = 0;
    while received < parts.len() {
        // Once told to stop, the parts not begun are dropped with the pool, and the rest stop at their next page.
        if sink.is_cancelled() {
            return Err(error(crate::export::progress::CANCELLED_MESSAGE));
        }
        if pool.failures() > 0 {
            crate::crash_reporting::report("pdf.worker_stopped", "panicked");
            return Err(error("a part was not drawn"));
        }
        if let Some((index, result)) = pool.wait_result(Duration::from_millis(20)) {
            finished[index] = Some(result);
            received += 1;
        }
    }
    let mut documents = Vec::new();
    for part in finished {
        documents.push(part.ok_or_else(|| {
            crate::crash_reporting::report("pdf.part_missing", "no_result");
            error("a part was not drawn")
        })??);
    }
    let rendered = started.elapsed();
    sink.report_line("Merging documents…");
    let merge_started = Instant::now();
    let bytes = join_pdfs(documents, plan.as_ref())?;
    let timings = PdfTimings {
        render: rendered,
        merge: merge_started.elapsed(),
        parts: parts.len(),
        workers: workers.min(parts.len()),
    };
    Ok((bytes, timings))
}

/// Joins PDF documents, one after another, into one.
pub(crate) fn join_pdfs(documents: Vec<Vec<u8>>, plan: &PageRenderPlanV1) -> Result<Vec<u8>, PdfExportError> {
    let mut next_id = 1u32;
    let mut pages: Vec<(ObjectId, Object)> = Vec::new();
    let mut objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut catalog: Option<(ObjectId, Object)> = None;
    let mut page_tree: Option<(ObjectId, Object)> = None;

    for bytes in documents {
        let mut document = Document::load_mem(&bytes).map_err(error)?;
        document.renumber_objects_with(next_id);
        next_id = document.max_id + 1;
        for id in document.get_pages().into_values() {
            let page = document.get_object(id).map_err(error)?.clone();
            pages.push((id, page));
        }
        for (id, object) in document.objects {
            match object.type_name().unwrap_or_default() {
                b"Catalog" => {
                    catalog.get_or_insert((id, object));
                }
                b"Pages" => {
                    page_tree.get_or_insert((id, object));
                }
                // The pages are put back below, and a document of pieces has no outline.
                b"Page" | b"Outlines" | b"Outline" => {}
                _ => {
                    objects.insert(id, object);
                }
            }
        }
    }
    let (catalog_id, catalog) = catalog.ok_or_else(|| error("no catalog"))?;
    let (tree_id, tree) = page_tree.ok_or_else(|| error("no page tree"))?;

    let mut merged = Document::with_version("1.4");
    // Cairo's documents are PDF 1.4, which has a table of offsets and not the stream of them that came after it.
    merged.reference_table.cross_reference_type = lopdf::xref::XrefType::CrossReferenceTable;
    let mut kids = Vec::new();
    for (id, page) in pages {
        let mut dictionary = page.as_dict().map_err(error)?.clone();
        dictionary.set("Parent", tree_id);
        merged.objects.insert(id, Object::Dictionary(dictionary));
        kids.push(Object::Reference(id));
    }
    let mut tree = tree.as_dict().map_err(error)?.clone();
    tree.set("Count", kids.len() as u32);
    tree.set("Kids", kids);
    merged.objects.insert(tree_id, Object::Dictionary(tree));
    let mut catalog = catalog.as_dict().map_err(error)?.clone();
    catalog.set("Pages", tree_id);
    catalog.remove(b"Outlines");
    merged.objects.insert(catalog_id, Object::Dictionary(catalog));
    merged.objects.extend(objects);
    merged.trailer.set("Root", catalog_id);
    merged.max_id = next_id;
    // What the pieces said about themselves went with their trailers; the document says it once.
    let info = document_info_dictionary(plan);
    if !info.is_empty() {
        let info_id = merged.add_object(info);
        merged.trailer.set("Info", info_id);
    }
    let mut out = Vec::new();
    merged.save_to(&mut out).map_err(error)?;
    Ok(out)
}

/// The title, author and subject of the document, as the entries of its information dictionary.
fn document_info_dictionary(plan: &PageRenderPlanV1) -> lopdf::Dictionary {
    let mut info = lopdf::Dictionary::new();
    let entries = [
        ("Title", Some(plan.report_title.as_str())),
        ("Author", plan.document_info.author.as_deref()),
        ("Subject", plan.document_info.subject.as_deref()),
    ];
    for (key, value) in entries {
        if let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) {
            info.set(key, pdf_text_string(text));
        }
    }
    info
}

/// A PDF text string: UTF-16 with a byte order mark, which any text can be written in.
fn pdf_text_string(text: &str) -> Object {
    let mut bytes = vec![0xFE, 0xFF];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_be_bytes());
    }
    Object::String(bytes, lopdf::StringFormat::Hexadecimal)
}

/// Takes the pages that are not wanted out of a finished PDF, keeping the pages at the zero-based positions in
/// `keep`. Taking pages out is done last, when it is known which are wanted, since a page taken out can only be
/// had back by drawing it again.
pub(crate) fn keep_pages(bytes: &[u8], keep: &[usize]) -> Result<Vec<u8>, PdfExportError> {
    let mut document = Document::load_mem(bytes).map_err(error)?;
    let pages = document.get_pages().len();
    let wanted: std::collections::BTreeSet<usize> = keep.iter().copied().filter(|position| *position < pages).collect();
    if wanted.is_empty() {
        return Err(error("no pages selected"));
    }
    if wanted.len() == pages {
        return Ok(bytes.to_vec());
    }
    // lopdf numbers pages from 1.
    let unwanted: Vec<u32> = (0..pages).filter(|position| !wanted.contains(position)).map(|position| position as u32 + 1).collect();
    document.delete_pages(&unwanted);
    document.prune_objects();
    document.reference_table.cross_reference_type = lopdf::xref::XrefType::CrossReferenceTable;
    let mut out = Vec::new();
    document.save_to(&mut out).map_err(error)?;
    Ok(out)
}

#[cfg(test)]
pub(crate) use tests::plan_of as test_plan;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::progress::ExportEvent;
    use crate::state::{
        LengthV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1, PageObjectV1, PageSetupV1, RectV1, ReportAssetsV1, ReportAttachmentsV1, TextFrameObjectV1,
        TextRunV1,
    };
    use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;

    /// A plan of `sets` page sets, a page each, with the name of the set written on the page.
    pub(crate) fn plan_of(sets: usize) -> PageRenderPlanV1 {
        let mut layout = PageLayoutV1 { page_setup: PageSetupV1::default_letter_portrait(), ..PageLayoutV1::default() };
        for n in 1..=sets {
            let id = format!("set-{n}");
            let mut page = PageDefinitionV1::new_default(id.clone(), format!("Set {n}"));
            page.setup = Some(PageSetupV1::default_letter_portrait());
            layout.page_definitions.push(page);
            let text = TextFrameObjectV1 { runs: vec![TextRunV1::Literal { value: format!("Page set number {n}") }], ..Default::default() };
            layout.objects.push(PageObjectV1::new(
                format!("text-{n}"),
                id,
                RectV1::new(LengthV1::points(36.0), LengthV1::points(36.0), LengthV1::points(300.0), LengthV1::points(30.0)),
                PageObjectKindV1::TextFrame(text),
            ));
        }
        derive_page_render_plan("Test", &[], &layout, &ReportAssetsV1::default(), &ReportAttachmentsV1::default(), None, &[]).expect("a plan")
    }

    fn page_count(bytes: &[u8]) -> usize {
        Document::load_mem(bytes).expect("a valid PDF").get_pages().len()
    }

    /// The text of an entry of a PDF's information dictionary, decoded from UTF-16.
    fn info_text(bytes: &[u8], key: &str) -> Option<String> {
        let document = Document::load_mem(bytes).unwrap();
        let info = document.trailer.get(b"Info").ok()?.as_reference().ok()?;
        let Object::String(raw, _) = document.get_dictionary(info).ok()?.get(key.as_bytes()).ok()? else { return None };
        let units: Vec<u16> = raw[2..].chunks_exact(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        String::from_utf16(&units).ok()
    }

    #[test]
    fn the_pdf_says_what_the_report_is_called_who_wrote_it_and_what_it_is_about() {
        let mut plan = plan_of(3);
        plan.report_title = "Quarterly sales \u{2013} r\u{e9}sum\u{e9}".to_string();
        plan.document_info.author = Some("Jo Writer".to_string());
        plan.document_info.subject = Some("Sales by region, for the board".to_string());
        let bytes = render_plan_pages_to_pdf_parallel(&plan, None, &ProgressSink::none()).unwrap();
        assert_eq!(info_text(&bytes, "Title").as_deref(), Some("Quarterly sales \u{2013} r\u{e9}sum\u{e9}"));
        assert_eq!(info_text(&bytes, "Author").as_deref(), Some("Jo Writer"));
        assert_eq!(info_text(&bytes, "Subject").as_deref(), Some("Sales by region, for the board"));
        // Taking pages out for a print job keeps them.
        let kept = keep_pages(&bytes, &[0, 2]).unwrap();
        assert_eq!(info_text(&kept, "Title").as_deref(), Some("Quarterly sales \u{2013} r\u{e9}sum\u{e9}"));
        assert_eq!(info_text(&kept, "Author").as_deref(), Some("Jo Writer"));
    }

    #[test]
    fn a_report_without_an_author_or_description_has_neither_in_its_pdf() {
        let mut plan = plan_of(2);
        plan.report_title = "Plain".to_string();
        let bytes = render_plan_pages_to_pdf_parallel(&plan, None, &ProgressSink::none()).unwrap();
        assert_eq!(info_text(&bytes, "Title").as_deref(), Some("Plain"));
        assert_eq!(info_text(&bytes, "Author"), None);
        assert_eq!(info_text(&bytes, "Subject"), None);
    }

    #[test]
    fn documents_are_split_so_that_threads_stay_busy_without_a_copy_of_the_fonts_for_every_page() {
        // Few pages: one to a document, as many documents as there are pages.
        assert_eq!(pages_per_part(13, 8), 1);
        assert_eq!(pages_per_part(1, 8), 1);
        // Many pages: no more than three documents for each thread.
        assert_eq!(pages_per_part(240, 8), 10);
        assert_eq!(pages_per_part(500, 4), 42);
        assert_eq!(pages_per_part(0, 4), 1);
    }

    #[relm4::gtk::test]
    fn pages_drawn_on_several_threads_come_out_as_one_document_in_the_order_they_were_asked_for() {
        let plan = plan_of(6);
        let sequential = render_plan_pages_to_pdf_observed(&plan, None, &|_| {}, &|| false).unwrap();
        for (workers, part) in [(2, 1), (3, 2), (6, 1)] {
            let parallel = render_with(&plan, None, workers, Some(part), &ProgressSink::none()).unwrap();
            assert_eq!(page_count(&parallel), 6, "{workers} workers, {part} to a part");
        }
        assert_eq!(page_count(&sequential), 6);
        // A selection, out of order, comes out in the order it was given.
        let selection = [4usize, 0, 2];
        let picked = render_with(&plan, Some(&selection), 3, Some(1), &ProgressSink::none()).unwrap();
        let sequential_pick = render_plan_pages_to_pdf_observed(&plan, Some(&selection), &|_| {}, &|| false).unwrap();
        let (mut got, mut expected) = (Document::load_mem(&picked).unwrap(), Document::load_mem(&sequential_pick).unwrap());
        let text_of = |document: &mut Document| document.get_pages().keys().map(|number| document.extract_text(&[*number]).unwrap_or_default().trim().to_string()).collect::<Vec<_>>();
        assert_eq!(text_of(&mut got).len(), 3);
        assert_eq!(text_of(&mut got), text_of(&mut expected));
    }

    #[relm4::gtk::test]
    fn nothing_selected_is_an_error_and_not_an_empty_document() {
        let plan = plan_of(3);
        assert!(render_with(&plan, Some(&[]), 4, None, &ProgressSink::none()).is_err());
        assert!(render_with(&plan, Some(&[99]), 4, None, &ProgressSink::none()).is_err());
    }

    #[relm4::gtk::test]
    fn the_merged_document_is_an_old_style_pdf_like_the_ones_it_is_made_of() {
        let plan = plan_of(3);
        let merged = render_with(&plan, None, 3, Some(1), &ProgressSink::none()).unwrap();
        assert!(merged.starts_with(b"%PDF-1.4"), "{:?}", String::from_utf8_lossy(&merged[..12]));
    }

    #[relm4::gtk::test]
    fn progress_names_the_total_and_the_page_sets_being_worked_on_and_ends_with_the_merge() {
        let plan = plan_of(4);
        let (sender, receiver) = std::sync::mpsc::channel();
        let sink = ProgressSink::new(sender);
        render_with(&plan, None, 4, Some(1), &sink).unwrap();
        let statuses: Vec<ExportStatus> = receiver.try_iter().filter_map(|event| if let ExportEvent::Progress(status) = event { Some(status) } else { None }).collect();
        // It starts at nothing done.
        assert_eq!(statuses.first().unwrap().lines, ["Total progress: 0 of 4 pages"]);
        // A page set is named only while it is being worked on, and with how far along it is.
        assert!(statuses.iter().any(|status| status.lines.len() == 2 && status.lines[1].starts_with("Set ") && status.lines[1].ends_with("0 of 1 page")), "{statuses:?}");
        // The total reaches all of them, and the last thing said is the merge.
        assert!(statuses.iter().any(|status| status.lines[0] == "Total progress: 4 of 4 pages"));
        assert_eq!(statuses.last().unwrap().lines, ["Merging documents…"]);
        // Once every page of a set is done it is not named any more.
        let finished_all = statuses.iter().find(|status| status.lines[0] == "Total progress: 4 of 4 pages").unwrap();
        assert_eq!(finished_all.lines.len(), 1);
    }

    #[relm4::gtk::test]
    fn an_export_that_is_one_part_still_reports_and_does_not_merge() {
        let plan = plan_of(1);
        let (sender, receiver) = std::sync::mpsc::channel();
        render_with(&plan, None, 4, None, &ProgressSink::new(sender)).unwrap();
        let lines: Vec<Vec<String>> = receiver.try_iter().filter_map(|event| if let ExportEvent::Progress(status) = event { Some(status.lines) } else { None }).collect();
        assert_eq!(lines.first().unwrap(), &["Total progress: 0 of 1 pages"]);
        assert_eq!(lines.last().unwrap(), &["Total progress: 1 of 1 pages"]);
        assert!(lines.iter().all(|status| status[0] != "Merging documents…"));
    }

    #[relm4::gtk::test]
    fn the_page_sets_named_are_the_ones_being_worked_on_and_no_more_than_fit_on_the_card() {
        let plan = plan_of(9);
        let selected: Vec<usize> = (0..9).collect();
        let sink = ProgressSink::none();
        let progress = PdfProgress::new(&plan, &selected, sink.clone());
        for sheet in 0..9 {
            progress.event(PdfPageEvent::Started(sheet));
        }
        progress.event(PdfPageEvent::Finished(0));
        let status = progress.state.lock().unwrap().status();
        assert_eq!(status.lines[0], "Total progress: 1 of 9 pages");
        // Eight are in progress; five are named, the page set that is done is not one of them, and the rest are counted.
        assert_eq!(status.lines.len(), 1 + 5 + 1);
        assert!(!status.lines.iter().any(|line| line.starts_with("Set 1:")));
        assert_eq!(status.lines.last().unwrap(), "and 3 more…");
    }

    #[relm4::gtk::test]
    fn pages_not_wanted_are_taken_out_of_the_finished_document_and_the_others_stay_in_order() {
        let plan = plan_of(5);
        let all = render_with(&plan, None, 3, Some(1), &ProgressSink::none()).unwrap();
        let text_of = |bytes: &[u8]| {
            let document = Document::load_mem(bytes).unwrap();
            document.get_pages().keys().map(|number| document.extract_text(&[*number]).unwrap_or_default().trim().to_string()).collect::<Vec<_>>()
        };
        let before = text_of(&all);
        let kept = keep_pages(&all, &[0, 2, 4]).unwrap();
        assert_eq!(text_of(&kept), vec![before[0].clone(), before[2].clone(), before[4].clone()]);
        assert!(kept.starts_with(b"%PDF-1.4"));
        // The document it was made from is as it was, so another choice can still be made from it.
        assert_eq!(page_count(&all), 5);
        let again = keep_pages(&all, &[1, 3]).unwrap();
        assert_eq!(text_of(&again), vec![before[1].clone(), before[3].clone()]);
        // Everything wanted is the document itself, and nothing wanted is an error.
        assert_eq!(keep_pages(&all, &[0, 1, 2, 3, 4]).unwrap(), all);
        assert!(keep_pages(&all, &[]).is_err());
        assert!(keep_pages(&all, &[99]).is_err());
    }

    #[relm4::gtk::test]
    fn telling_an_export_to_stop_ends_it_with_the_cancelled_message_and_no_document() {
        use crate::export::progress::{CANCELLED_MESSAGE, ExportCancel};
        let plan = plan_of(6);
        let (sender, _receiver) = std::sync::mpsc::channel();
        let cancel = ExportCancel::new();
        cancel.cancel();
        let many_parts = render_with(&plan, None, 3, Some(1), &ProgressSink::with_cancel(sender.clone(), cancel.clone()));
        assert_eq!(many_parts.unwrap_err().message, CANCELLED_MESSAGE);
        let one_part = render_with(&plan, None, 1, None, &ProgressSink::with_cancel(sender, cancel));
        assert_eq!(one_part.unwrap_err().message, CANCELLED_MESSAGE);
    }
}
