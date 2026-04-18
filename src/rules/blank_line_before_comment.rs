use std::ops::Range;

use crate::{Edit, Rule};

pub struct BlankLineBeforeComment;

impl Rule for BlankLineBeforeComment {
    fn name(&self) -> &'static str {
        "blank-line-before-comment"
    }

    fn apply(&self, source: &str, ast: &syn::File) -> Vec<Edit> {
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };

        let byte_kinds = classify_bytes(source);
        let lines = compute_lines(source);
        let attr_mask = attr_mask_from_ast(source, ast);
        let skip_ranges = skip_ranges_from_ast(ast);

        let mut edits = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            if !is_header_line(&byte_kinds, lines[i].clone(), &attr_mask) {
                i += 1;
                continue;
            }
            let start = i;
            while i < lines.len()
                && is_header_line(&byte_kinds, lines[i].clone(), &attr_mask)
            {
                i += 1;
            }
            let end = i;

            let block = lines[start].start..lines[end - 1].end;
            if overlaps_any(&block, &skip_ranges) {
                continue;
            }

            try_emit_edit(&mut edits, source, lines[start].start, newline);
        }

        edits.sort_by_key(|e| (e.range.start, e.range.end));
        edits.dedup_by(|a, b| a.range == b.range && a.replacement == b.replacement);
        edits
    }
}

fn try_emit_edit(edits: &mut Vec<Edit>, source: &str, line_start: usize, newline: &str) {
    if line_start == 0 {
        return;
    }
    let above = &source[..line_start];
    let mut cursor = above.len();
    loop {
        if cursor == 0 {
            return;
        }
        if above.as_bytes()[cursor - 1] != b'\n' {
            return;
        }
        let prev_nl = above[..cursor - 1].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line = &above[prev_nl..cursor - 1];
        let trimmed = line.trim_end_matches('\r');
        if trimmed.trim().is_empty() {
            cursor = prev_nl;
        } else {
            break;
        }
    }
    let end_of_content = cursor;
    let current = &source[end_of_content..line_start];
    if current == newline {
        return;
    }
    edits.push(Edit {
        range: end_of_content..line_start,
        replacement: newline.to_string(),
    });
}

fn overlaps_any(r: &Range<usize>, ranges: &[Range<usize>]) -> bool {
    ranges.iter().any(|s| s.start < r.end && r.start < s.end)
}

// --- line / byte classification -------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum ByteKind {
    Ws,
    Code,
    Comment,
}

fn compute_lines(source: &str) -> Vec<Range<usize>> {
    let bytes = source.as_bytes();
    let n = bytes.len();
    let mut lines = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            lines.push(start..i + 1);
            start = i + 1;
        }
    }
    if start < n {
        lines.push(start..n);
    }
    lines
}

fn is_header_line(kinds: &[ByteKind], range: Range<usize>, attr_mask: &[bool]) -> bool {
    let mut saw_something = false;
    for i in range {
        match kinds[i] {
            ByteKind::Ws => {}
            ByteKind::Comment => saw_something = true,
            ByteKind::Code => {
                if !attr_mask.get(i).copied().unwrap_or(false) {
                    return false;
                }
                saw_something = true;
            }
        }
    }
    saw_something
}

fn classify_bytes(source: &str) -> Vec<ByteKind> {
    let b = source.as_bytes();
    let n = b.len();
    let mut out = vec![ByteKind::Code; n];
    let mut i = 0;

    while i < n {
        let c = b[i];
        let c1 = b.get(i + 1).copied().unwrap_or(0);

        if c == b'/' && c1 == b'/' {
            let start = i;
            while i < n && b[i] != b'\n' {
                i += 1;
            }
            for k in start..i {
                out[k] = ByteKind::Comment;
            }
            continue;
        }
        if c == b'/' && c1 == b'*' {
            let start = i;
            i += 2;
            let mut depth: usize = 1;
            while i < n && depth > 0 {
                if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            for k in start..i {
                out[k] = ByteKind::Comment;
            }
            continue;
        }
        if c == b'"' {
            let start = i;
            i += 1;
            while i < n {
                if b[i] == b'\\' && i + 1 < n {
                    i += 2;
                } else if b[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            for k in start..i {
                out[k] = ByteKind::Code;
            }
            continue;
        }
        if c == b'r' {
            let mut j = i + 1;
            let mut hashes = 0;
            while j < n && b[j] == b'#' {
                hashes += 1;
                j += 1;
            }
            if j < n && b[j] == b'"' {
                let start = i;
                j += 1;
                while j < n {
                    if b[j] == b'"' {
                        let mut k = 0;
                        while k < hashes && b.get(j + 1 + k) == Some(&b'#') {
                            k += 1;
                        }
                        if k == hashes {
                            j += 1 + hashes;
                            break;
                        }
                    }
                    j += 1;
                }
                for k in start..j {
                    out[k] = ByteKind::Code;
                }
                i = j;
                continue;
            }
        }
        if c == b'\'' {
            let mut j = i + 1;
            let found = loop {
                if j >= n || b[j] == b'\n' {
                    break None;
                }
                if j - i > 10 {
                    break None;
                }
                if b[j] == b'\\' {
                    j += 2;
                    continue;
                }
                if b[j] == b'\'' {
                    break Some(j);
                }
                j += 1;
            };
            if let Some(end) = found {
                for k in i..=end {
                    out[k] = ByteKind::Code;
                }
                i = end + 1;
                continue;
            }
            out[i] = ByteKind::Code;
            i += 1;
            continue;
        }
        if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
            out[i] = ByteKind::Ws;
            i += 1;
            continue;
        }
        out[i] = ByteKind::Code;
        i += 1;
    }

    out
}

// --- AST-driven info: attribute byte ranges and skip item ranges ----------

fn attr_mask_from_ast(source: &str, ast: &syn::File) -> Vec<bool> {
    let mut mask = vec![false; source.len()];
    let mut collector = AstCollector {
        attr_ranges: Vec::new(),
        skip_ranges: Vec::new(),
        skip_depth: 0,
    };
    collector.walk_file(ast);
    for r in &collector.attr_ranges {
        let end = r.end.min(mask.len());
        for b in r.start..end {
            mask[b] = true;
        }
    }
    mask
}

fn skip_ranges_from_ast(ast: &syn::File) -> Vec<Range<usize>> {
    let mut collector = AstCollector {
        attr_ranges: Vec::new(),
        skip_ranges: Vec::new(),
        skip_depth: 0,
    };
    collector.walk_file(ast);
    collector.skip_ranges
}

struct AstCollector {
    attr_ranges: Vec<Range<usize>>,
    skip_ranges: Vec<Range<usize>>,
    skip_depth: usize,
}

impl AstCollector {
    fn walk_file(&mut self, file: &syn::File) {
        for item in &file.items {
            self.walk_item(item);
        }
    }

    fn walk_item(&mut self, item: &syn::Item) {
        let attrs = item_attrs(item);
        let item_skip = match attrs {
            Some(a) => self.collect(a, Some(item_span(item))),
            None => false,
        };

        let restore = self.skip_depth;
        if item_skip {
            self.skip_depth += 1;
        }

        match item {
            syn::Item::Struct(s) => {
                for f in s.fields.iter() {
                    self.collect(&f.attrs, None);
                }
            }
            syn::Item::Union(u) => {
                for f in &u.fields.named {
                    self.collect(&f.attrs, None);
                }
            }
            syn::Item::Enum(e) => {
                for v in &e.variants {
                    let vskip = self.collect(&v.attrs, None);
                    let r = self.skip_depth;
                    if vskip {
                        self.skip_depth += 1;
                    }
                    for f in v.fields.iter() {
                        self.collect(&f.attrs, None);
                    }
                    self.skip_depth = r;
                }
            }
            syn::Item::Impl(i) => {
                for it in &i.items {
                    self.walk_impl_item(it);
                }
            }
            syn::Item::Trait(t) => {
                for it in &t.items {
                    self.walk_trait_item(it);
                }
            }
            syn::Item::Mod(m) => {
                if let Some((_, items)) = &m.content {
                    for it in items {
                        self.walk_item(it);
                    }
                }
            }
            syn::Item::Fn(f) => {
                self.walk_block(&f.block);
            }
            _ => {}
        }

        self.skip_depth = restore;
    }

    fn walk_block(&mut self, block: &syn::Block) {
        for stmt in &block.stmts {
            if let syn::Stmt::Item(item) = stmt {
                self.walk_item(item);
            }
        }
    }

    fn walk_impl_item(&mut self, item: &syn::ImplItem) {
        let attrs = impl_item_attrs(item);
        let skip = match attrs {
            Some(a) => self.collect(a, Some(impl_item_span(item))),
            None => false,
        };
        let restore = self.skip_depth;
        if skip {
            self.skip_depth += 1;
        }
        if let syn::ImplItem::Fn(f) = item {
            self.walk_block(&f.block);
        }
        self.skip_depth = restore;
    }

    fn walk_trait_item(&mut self, item: &syn::TraitItem) {
        let attrs = trait_item_attrs(item);
        let skip = match attrs {
            Some(a) => self.collect(a, Some(trait_item_span(item))),
            None => false,
        };
        let restore = self.skip_depth;
        if skip {
            self.skip_depth += 1;
        }
        if let syn::TraitItem::Fn(f) = item {
            if let Some(block) = &f.default {
                self.walk_block(block);
            }
        }
        self.skip_depth = restore;
    }

    fn collect(&mut self, attrs: &[syn::Attribute], span: Option<Range<usize>>) -> bool {
        for a in attrs {
            if matches!(a.style, syn::AttrStyle::Outer) {
                let start = a.pound_token.span.byte_range().start;
                let end = attr_end_byte(a);
                if end > start {
                    self.attr_ranges.push(start..end);
                }
            }
        }
        let self_skip = has_rustfmt_skip(attrs);
        let effective_skip = self_skip || self.skip_depth > 0;
        if effective_skip {
            if let Some(s) = span {
                if s.end > s.start {
                    self.skip_ranges.push(s);
                }
            }
        }
        self_skip
    }
}

fn has_rustfmt_skip(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        let segs = &a.path().segments;
        segs.len() == 2 && segs[0].ident == "rustfmt" && segs[1].ident == "skip"
    })
}

fn attr_end_byte(a: &syn::Attribute) -> usize {
    use syn::spanned::Spanned;
    let s = a.span().byte_range();
    let pound = a.pound_token.span.byte_range();
    s.end.max(pound.end)
}

fn item_span(item: &syn::Item) -> Range<usize> {
    use syn::spanned::Spanned;
    item.span().byte_range()
}

fn impl_item_span(item: &syn::ImplItem) -> Range<usize> {
    use syn::spanned::Spanned;
    item.span().byte_range()
}

fn trait_item_span(item: &syn::TraitItem) -> Range<usize> {
    use syn::spanned::Spanned;
    item.span().byte_range()
}

fn item_attrs(item: &syn::Item) -> Option<&[syn::Attribute]> {
    use syn::Item;
    Some(match item {
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::Fn(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::TraitAlias(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => return None,
    })
}

fn impl_item_attrs(item: &syn::ImplItem) -> Option<&[syn::Attribute]> {
    use syn::ImplItem;
    Some(match item {
        ImplItem::Const(i) => &i.attrs,
        ImplItem::Fn(i) => &i.attrs,
        ImplItem::Type(i) => &i.attrs,
        ImplItem::Macro(i) => &i.attrs,
        _ => return None,
    })
}

fn trait_item_attrs(item: &syn::TraitItem) -> Option<&[syn::Attribute]> {
    use syn::TraitItem;
    Some(match item {
        TraitItem::Const(i) => &i.attrs,
        TraitItem::Fn(i) => &i.attrs,
        TraitItem::Type(i) => &i.attrs,
        TraitItem::Macro(i) => &i.attrs,
        _ => return None,
    })
}
