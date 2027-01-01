//! A virtualized table with sortable columns, shared by all the tabs.

use std::borrow::Cow;
use std::cmp::Ordering;

use egui_extras::{Column as TableColumn, TableBuilder};

use crate::filter::normalize;
use crate::store::Store;

/// Content of a cell, which also decides how its column is sorted.
pub enum Value<'a> {
    Text(Cow<'a, str>),
    Int(Option<u64>),
    Decimal(Option<f64>),
}

impl<'a> Value<'a> {
    pub fn text(text: &'a str) -> Self {
        Value::Text(Cow::Borrowed(text))
    }

    pub fn display(&self) -> Cow<'_, str> {
        match self {
            Value::Text(text) => Cow::Borrowed(text),
            Value::Int(Some(n)) => Cow::Owned(group_thousands(*n)),
            Value::Decimal(Some(x)) => Cow::Owned(decimal(*x)),
            Value::Int(None) | Value::Decimal(None) => Cow::Borrowed("–"),
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Value::Int(n) => n.map(|n| n as f64),
            Value::Decimal(x) => *x,
            Value::Text(_) => None,
        }
    }
}

pub fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut result = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            result.push('\u{a0}');
        }
        result.push(digit);
    }
    result
}

pub fn decimal(x: f64) -> String {
    let tenths = (x.abs() * 10.0).round() as u64;
    format!("{},{}", group_thousands(tenths / 10), tenths % 10)
}

pub struct Column {
    pub title: &'static str,
    pub width: f32,
    pub value: for<'a> fn(&'a Store, usize) -> Value<'a>,
}

#[derive(Default)]
pub struct TableState {
    sort_column: usize,
    descending: bool,
    /// Indices of the items to display, filtered and sorted.
    rows: Vec<usize>,
    up_to_date: bool,
}

impl TableState {
    pub fn invalidate(&mut self) {
        self.up_to_date = false;
    }

    /// Recomputes the displayed rows if something changed since the last time.
    pub fn refresh(
        &mut self,
        store: &Store,
        columns: &[Column],
        total: usize,
        accepts: impl Fn(usize) -> bool,
    ) {
        if self.up_to_date {
            return;
        }
        self.rows = (0..total).filter(|&i| accepts(i)).collect();
        sort(
            &mut self.rows,
            store,
            &columns[self.sort_column],
            self.descending,
        );
        self.up_to_date = true;
    }

    /// Shows the table and returns the index of the clicked item.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        store: &Store,
        columns: &[Column],
        selected: Option<usize>,
    ) -> Option<usize> {
        let mut clicked = None;
        let mut sort_by = None;
        ui.label(format!(
            "{} résultat(s)",
            group_thousands(self.rows.len() as u64)
        ));

        egui::ScrollArea::horizontal().show(ui, |ui| {
            let mut table = TableBuilder::new(ui)
                .striped(true)
                .sense(egui::Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
            for column in columns {
                table = table.column(
                    TableColumn::initial(column.width)
                        .clip(true)
                        .resizable(true),
                );
            }
            table
                .header(22.0, |mut header| {
                    for (i, column) in columns.iter().enumerate() {
                        header.col(|ui| {
                            let arrow = match (i == self.sort_column, self.descending) {
                                (false, _) => "",
                                (true, false) => " ⏶",
                                (true, true) => " ⏷",
                            };
                            let title = egui::RichText::new(format!("{}{arrow}", column.title));
                            if ui
                                .add(egui::Button::new(title.strong()).frame(false))
                                .clicked()
                            {
                                sort_by = Some(i);
                            }
                        });
                    }
                })
                .body(|body| {
                    body.rows(18.0, self.rows.len(), |mut row| {
                        let item = self.rows[row.index()];
                        row.set_selected(selected == Some(item));
                        for column in columns {
                            row.col(|ui| {
                                let value = (column.value)(store, item);
                                ui.add(egui::Label::new(value.display()).selectable(false));
                            });
                        }
                        if row.response().clicked() {
                            clicked = Some(item);
                        }
                    });
                });
        });

        if let Some(column) = sort_by {
            self.descending = column == self.sort_column && !self.descending;
            self.sort_column = column;
            self.invalidate();
            ui.request_repaint();
        }
        clicked
    }
}

/// Sorts item indices by a column. Missing numbers always come last.
fn sort(rows: &mut [usize], store: &Store, column: &Column, descending: bool) {
    let directed = |ordering: Ordering| {
        if descending {
            ordering.reverse()
        } else {
            ordering
        }
    };
    let is_text = rows
        .first()
        .is_some_and(|&i| matches!((column.value)(store, i), Value::Text(_)));
    if is_text {
        let mut keyed: Vec<(String, usize)> = rows
            .iter()
            .map(|&i| (normalize(&(column.value)(store, i).display()), i))
            .collect();
        keyed.sort_by(|a, b| directed(a.0.cmp(&b.0)));
        for (row, (_, i)) in rows.iter_mut().zip(keyed) {
            *row = i;
        }
    } else {
        rows.sort_by(|&a, &b| {
            let a = (column.value)(store, a).number();
            let b = (column.value)(store, b).number();
            match (a, b) {
                (Some(a), Some(b)) => directed(a.total_cmp(&b)),
                (a, b) => b.is_some().cmp(&a.is_some()),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::sample;

    fn population(store: &Store, i: usize) -> Value<'_> {
        Value::Int(store.communes[i].item.population)
    }

    #[test]
    fn missing_numbers_stay_last() {
        let store = sample();
        let column = Column {
            title: "",
            width: 0.0,
            value: population,
        };
        let mut rows = vec![0, 1, 2];
        sort(&mut rows, &store, &column, false);
        assert_eq!(rows, [0, 1, 2]);
        sort(&mut rows, &store, &column, true);
        assert_eq!(rows, [1, 0, 2]);
    }

    #[test]
    fn number_formats() {
        assert_eq!(group_thousands(1_234_567), "1\u{a0}234\u{a0}567");
        assert_eq!(decimal(1234.56), "1\u{a0}234,6");
    }
}
