use super::{node::NodeId, Document, Element};
use html5ever::{local_name, namespace_url, ns, Attribute, LocalName, QualName};

const MAX_COLUMN_SPAN: u64 = 1000;
const MAX_ROW_SPAN: u64 = 65534;

impl Document {
    pub(crate) fn annotate_table_columns(&mut self) {
        let name = QualName::new(None, ns!(), "bd-column-count".into());
        for index in 0..self.elements.len() {
            let id = self.elements[index];
            let Some(table) = self.as_element(id) else {
                continue;
            };
            if table.name().ns != ns!(html) || table.name().local != local_name!("table") {
                continue;
            }
            let count = self.table_width(id).to_string();
            let table = self[id].as_element_mut().expect("Expected a table");
            let attrs = &mut table.attributes.attributes;
            if let Some(attr) = attrs.iter_mut().find(|attr| attr.name == name) {
                attr.value = count.into();
            } else {
                attrs.push(Attribute {
                    name: name.clone(),
                    value: count.into(),
                });
            }
        }
    }

    fn html_children(&self, parent: NodeId) -> impl Iterator<Item = Element<'_>> {
        self.children(parent)
            .filter_map(|id| self.as_element(id))
            .filter(|child| child.name().ns == ns!(html))
    }

    fn table_width(&self, table: NodeId) -> u64 {
        let mut width = 0;
        let mut started_rows = false;
        let mut implicit_group = RowGroup::default();
        for child in self.html_children(table) {
            match child.name().local {
                local_name!("colgroup") if !started_rows => {
                    let cols: u64 = self
                        .html_children(child.node_id)
                        .filter(|col| col.name().local == local_name!("col"))
                        .map(|col| span(&col, local_name!("span"), 1, MAX_COLUMN_SPAN))
                        .sum();
                    width += if cols == 0 {
                        span(&child, local_name!("span"), 1, MAX_COLUMN_SPAN)
                    } else {
                        cols
                    };
                }
                local_name!("tr") => {
                    started_rows = true;
                    width = width.max(implicit_group.row_width(self, child.node_id));
                }
                local_name!("thead") | local_name!("tbody") | local_name!("tfoot") => {
                    started_rows = true;
                    implicit_group = RowGroup::default();
                    // Groups share only the maximum width, so footers can be counted in place.
                    let mut group = RowGroup::default();
                    for row in self
                        .html_children(child.node_id)
                        .filter(|row| row.name().local == local_name!("tr"))
                    {
                        width = width.max(group.row_width(self, row.node_id));
                    }
                }
                _ => {}
            }
        }
        width
    }
}

// HTML integer attributes use the leading run of digits, not a whole-string parse.
fn span(element: &Element<'_>, attr: LocalName, min: u64, max: u64) -> u64 {
    let Some(value) = element.attributes().get(attr) else {
        return 1;
    };
    let value = value.trim_start_matches([' ', '\t', '\n', '\x0c', '\r']);
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return 1;
    }
    let number = digits
        .bytes()
        .take_while(u8::is_ascii_digit)
        .fold(0, |n, b| (n * 10 + u64::from(b - b'0')).min(max));
    if value.starts_with('-') && number != 0 {
        1
    } else {
        number.max(min)
    }
}

struct RowSpan {
    start: u64,
    end: u64,
    until_row: u64,
}

#[derive(Default)]
struct RowGroup {
    row: u64,
    occupied: Vec<RowSpan>,
}

impl RowGroup {
    fn row_width(&mut self, document: &Document, row: NodeId) -> u64 {
        self.occupied.retain(|span| span.until_row > self.row);
        let mut occupied = self.occupied.iter().peekable();
        let mut new_spans = Vec::new();
        let mut column = 0;
        for cell in document
            .html_children(row)
            .filter(|cell| matches!(cell.name().local, local_name!("td") | local_name!("th")))
        {
            while let Some(span) = occupied.next_if(|span| span.start <= column) {
                column = column.max(span.end);
            }
            let end = column + span(&cell, local_name!("colspan"), 1, MAX_COLUMN_SPAN);
            let rows = span(&cell, local_name!("rowspan"), 0, MAX_ROW_SPAN);
            if rows != 1 {
                new_spans.push(RowSpan {
                    start: column,
                    end,
                    until_row: if rows == 0 { u64::MAX } else { self.row + rows },
                });
            }
            column = end;
        }
        if !new_spans.is_empty() {
            // Store one interval per spanning cell, not one entry per covered column.
            self.occupied.extend(new_spans);
            self.occupied.sort_unstable_by_key(|span| span.start);
        }
        self.row += 1;
        column
    }
}
