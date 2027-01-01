use std::collections::{HashMap, HashSet, VecDeque};

use facet_core::{Def, Field, PointerType, Shape, StructKind, Type, UserType};

use crate::schema::from_schema::docs_from_lines;
use crate::shape::{DescribedShapeKind, DescribedShapeMember};

/// Structured description of a Facet [`Shape`] produced by [`crate::describe_shape`].
#[derive(Debug, Clone, PartialEq, Eq, facet::Facet)]
pub struct DescribedShapeType {
    /// Concise display name with transparent pointer wrappers removed.
    pub type_name: String,
    /// High-level structural kind of this type.
    pub kind: DescribedShapeKind,
    /// Optional first-paragraph doc summary from Facet metadata.
    pub doc: Option<String>,
    /// Direct fields, variants, tuple elements, or container components.
    pub members: Vec<DescribedShapeMember>,
}

struct ExtractedMember {
    name: String,
    shape: Option<&'static Shape>,
    doc: Option<String>,
}

impl DescribedShapeType {
    /// Describe `root` and its referenced nested types breadth-first up to `depth`.
    ///
    /// At `depth == 0`, only `root`'s header is included (with no members).
    /// At `depth == 1`, `root` and its direct members are included.
    /// At `depth == 2` (the default), referenced nested types are expanded one
    /// level deeper, and so on.
    pub fn describe(root: &'static Shape, depth: usize) -> Vec<Self> {
        let root = unwrap_transparent_pointers(root);
        let mut types = Vec::new();
        let mut visited: HashMap<&'static Shape, usize> = HashMap::new();
        let mut pending: VecDeque<(&'static Shape, usize)> = VecDeque::new();

        visited.insert(root, 0);
        pending.push_back((root, 0));

        // Breadth-first traversal explains each type once at its closest use
        // and guarantees recursive or shared graphs stay bounded.
        while let Some((shape, level)) = pending.pop_front() {
            let kind = classify_shape(shape);
            let doc = doc_summary(shape.doc);
            let mut members = Vec::new();

            if level < depth {
                match &kind {
                    DescribedShapeKind::Transparent { .. } => {
                        if level + 1 < depth
                            && let Some(inner) = shape.inner
                        {
                            enqueue_referenced_types(inner, level + 1, &mut visited, &mut pending);
                        }
                    }
                    DescribedShapeKind::Proxy { .. } => {
                        if level + 1 < depth
                            && let Some(proxy) = shape.proxy
                        {
                            enqueue_referenced_types(
                                proxy.shape,
                                level + 1,
                                &mut visited,
                                &mut pending,
                            );
                        }
                    }
                    _ => {
                        for extracted in extract_members(shape) {
                            let type_name = extracted.shape.map(display_type_name);
                            if level + 1 < depth
                                && let Some(child_shape) = extracted.shape
                            {
                                enqueue_referenced_types(
                                    child_shape,
                                    level + 1,
                                    &mut visited,
                                    &mut pending,
                                );
                            }
                            members.push(DescribedShapeMember::new(
                                extracted.name,
                                type_name,
                                extracted.doc,
                            ));
                        }
                    }
                }
            }

            types.push(Self {
                type_name: display_type_name(shape),
                kind,
                doc,
                members,
            });
        }

        types
    }
}

/// Unwrap transparent smart-pointer and reference wrappers (`Arc`, `Box`, `Rc`,
/// `Cow`, `&T`) that are transparent on the wire.
pub(crate) fn unwrap_transparent_pointers(mut shape: &'static Shape) -> &'static Shape {
    let mut visited = HashSet::new();
    while visited.insert(shape) {
        if let Def::Pointer(pointer) = shape.def {
            if pointer.vtable.borrow_fn.is_none() {
                break;
            }
            let Some(pointee) = pointer.pointee() else {
                break;
            };
            shape = pointee;
            continue;
        }
        if matches!(shape.def, Def::Undefined)
            && let Type::Pointer(PointerType::Reference(reference)) = shape.ty
        {
            shape = reference.target();
            continue;
        }
        break;
    }
    shape
}

/// Render a concise display type name with transparent pointer wrappers removed
/// from both the root and standard containers.
pub(crate) fn display_type_name(shape: &'static Shape) -> String {
    let mut visited = HashSet::new();
    display_type_name_inner(shape, &mut visited)
}

fn display_type_name_inner(shape: &'static Shape, visited: &mut HashSet<&'static Shape>) -> String {
    let shape = unwrap_transparent_pointers(shape);
    if !visited.insert(shape) {
        return shape.to_string();
    }

    let rendered = match shape.def {
        Def::List(list) if !shape.type_params.is_empty() => format!(
            "{}<{}>",
            shape.type_identifier,
            display_type_name_inner(list.t(), visited),
        ),
        Def::Set(set) if !shape.type_params.is_empty() => format!(
            "{}<{}>",
            shape.type_identifier,
            display_type_name_inner(set.t(), visited),
        ),
        Def::Option(option) if !shape.type_params.is_empty() => format!(
            "{}<{}>",
            shape.type_identifier,
            display_type_name_inner(option.t(), visited),
        ),
        Def::Map(map) if !shape.type_params.is_empty() => format!(
            "{}<{}, {}>",
            shape.type_identifier,
            display_type_name_inner(map.k(), visited),
            display_type_name_inner(map.v(), visited),
        ),
        Def::Result(result) if !shape.type_params.is_empty() => format!(
            "{}<{}, {}>",
            shape.type_identifier,
            display_type_name_inner(result.t(), visited),
            display_type_name_inner(result.e(), visited),
        ),
        Def::Array(array) => format!(
            "[{}; {}]",
            display_type_name_inner(array.t(), visited),
            array.n,
        ),
        Def::Slice(slice) => format!("[{}]", display_type_name_inner(slice.t(), visited)),
        _ => match shape.ty {
            Type::User(UserType::Struct(record)) if record.kind == StructKind::Tuple => {
                if record.fields.is_empty() {
                    "()".to_string()
                } else if record.fields.len() == 1 {
                    format!(
                        "({},)",
                        display_type_name_inner(record.fields[0].shape(), visited),
                    )
                } else {
                    let parts: Vec<String> = record
                        .fields
                        .iter()
                        .map(|field| display_type_name_inner(field.shape(), visited))
                        .collect();
                    format!("({})", parts.join(", "))
                }
            }
            _ => shape.to_string(),
        },
    };

    visited.remove(shape);
    rendered
}

pub(crate) fn classify_shape(shape: &'static Shape) -> DescribedShapeKind {
    if let Some(proxy) = shape.proxy {
        return DescribedShapeKind::Proxy {
            proxy: display_type_name(proxy.shape),
        };
    }
    if shape.is_transparent()
        && let Some(inner) = shape.inner
        && !std::ptr::eq(inner, shape)
    {
        return DescribedShapeKind::Transparent {
            inner: display_type_name(inner),
        };
    }

    match shape.def {
        Def::List(_) | Def::Array(_) | Def::Slice(_) | Def::NdArray(_) => DescribedShapeKind::List,
        Def::Set(_) => DescribedShapeKind::Set,
        Def::Map(_) => DescribedShapeKind::Map,
        Def::Option(_) => DescribedShapeKind::Option,
        Def::Result(_) => DescribedShapeKind::Result,
        Def::DynamicValue(_) => DescribedShapeKind::Dynamic,
        Def::Scalar => DescribedShapeKind::Scalar,
        _ => match shape.ty {
            Type::User(UserType::Struct(record)) => match record.kind {
                StructKind::Unit => DescribedShapeKind::UnitStruct,
                StructKind::Tuple => DescribedShapeKind::Tuple,
                StructKind::Struct | StructKind::TupleStruct => DescribedShapeKind::Struct,
            },
            Type::User(UserType::Enum(_)) => DescribedShapeKind::Enum,
            _ => DescribedShapeKind::Scalar,
        },
    }
}

fn extract_members(shape: &'static Shape) -> Vec<ExtractedMember> {
    match shape.def {
        Def::Array(array) => {
            return vec![ExtractedMember {
                name: "item".to_string(),
                shape: Some(array.t()),
                doc: None,
            }];
        }
        Def::List(list) => {
            return vec![ExtractedMember {
                name: "item".to_string(),
                shape: Some(list.t()),
                doc: None,
            }];
        }
        Def::Slice(slice) => {
            return vec![ExtractedMember {
                name: "item".to_string(),
                shape: Some(slice.t()),
                doc: None,
            }];
        }
        Def::NdArray(array) => {
            return vec![ExtractedMember {
                name: "item".to_string(),
                shape: Some(array.t()),
                doc: None,
            }];
        }
        Def::Set(set) => {
            return vec![ExtractedMember {
                name: "item".to_string(),
                shape: Some(set.t()),
                doc: None,
            }];
        }
        Def::Map(map) => {
            return vec![
                ExtractedMember {
                    name: "key".to_string(),
                    shape: Some(map.k()),
                    doc: None,
                },
                ExtractedMember {
                    name: "value".to_string(),
                    shape: Some(map.v()),
                    doc: None,
                },
            ];
        }
        Def::Option(option) => {
            return vec![ExtractedMember {
                name: "Some".to_string(),
                shape: Some(option.t()),
                doc: None,
            }];
        }
        Def::Result(result) => {
            return vec![
                ExtractedMember {
                    name: "Ok".to_string(),
                    shape: Some(result.t()),
                    doc: None,
                },
                ExtractedMember {
                    name: "Err".to_string(),
                    shape: Some(result.e()),
                    doc: None,
                },
            ];
        }
        Def::Pointer(pointer) => {
            return pointer
                .pointee()
                .map(|pointee| ExtractedMember {
                    name: "pointee".to_string(),
                    shape: Some(pointee),
                    doc: None,
                })
                .into_iter()
                .collect();
        }
        Def::Scalar | Def::DynamicValue(_) => return Vec::new(),
        _ => {}
    }

    match shape.ty {
        Type::User(UserType::Struct(record)) => {
            let mut members = Vec::new();
            let mut seen_flattened = HashSet::new();
            seen_flattened.insert(shape);
            collect_struct_fields(record.fields, &mut seen_flattened, &mut members);
            members
        }
        Type::User(UserType::Enum(enumeration)) => {
            let mut members = Vec::new();
            for variant in enumeration.variants {
                let variant_name = variant.effective_name();
                let variant_doc = doc_summary(variant.doc);
                let visible_fields: Vec<&Field> = variant
                    .data
                    .fields
                    .iter()
                    .filter(|field| is_visible_field(field))
                    .collect();

                if visible_fields.is_empty() {
                    members.push(ExtractedMember {
                        name: variant_name.to_string(),
                        shape: None,
                        doc: variant_doc,
                    });
                    continue;
                }

                if variant.data.kind == StructKind::TupleStruct && visible_fields.len() == 1 {
                    let field = visible_fields[0];
                    members.push(ExtractedMember {
                        name: variant_name.to_string(),
                        shape: Some(effective_field_shape(field)),
                        doc: variant_doc.or_else(|| doc_summary(field.doc)),
                    });
                    continue;
                }

                for field in visible_fields {
                    members.push(ExtractedMember {
                        name: format!("{variant_name}.{}", field.effective_name()),
                        shape: Some(effective_field_shape(field)),
                        doc: doc_summary(field.doc),
                    });
                }
            }
            members
        }
        _ => Vec::new(),
    }
}

fn collect_struct_fields(
    fields: &'static [Field],
    seen_flattened: &mut HashSet<&'static Shape>,
    members: &mut Vec<ExtractedMember>,
) {
    for field in fields {
        if !is_visible_field(field) {
            continue;
        }

        if field.is_flattened() && field.proxy.is_none() {
            let inner_shape = unwrap_transparent_pointers(field.shape());
            if matches!(inner_shape.def, Def::Undefined)
                && inner_shape.proxy.is_none()
                && !inner_shape.is_transparent()
                && let Type::User(UserType::Struct(inner_struct)) = inner_shape.ty
                && inner_struct.kind == StructKind::Struct
                && seen_flattened.insert(inner_shape)
            {
                collect_struct_fields(inner_struct.fields, seen_flattened, members);
                seen_flattened.remove(inner_shape);
                continue;
            }
        }

        members.push(ExtractedMember {
            name: field.effective_name().to_string(),
            shape: Some(effective_field_shape(field)),
            doc: doc_summary(field.doc),
        });
    }
}

fn is_visible_field(field: &Field) -> bool {
    !field.is_sensitive() && !field.should_skip_serializing_unconditional() && !field.is_metadata()
}

fn effective_field_shape(field: &Field) -> &'static Shape {
    field
        .proxy
        .map(|proxy| proxy.shape)
        .unwrap_or_else(|| field.shape())
}

/// Queue any named/expandable nested types referenced inside `shape` (unwrapping
/// standard containers and tuples so callers do not waste depth hops on
/// `Option<T>` or `Vec<T>` wrapper blocks when inspecting struct fields).
fn enqueue_referenced_types(
    shape: &'static Shape,
    level: usize,
    visited: &mut HashMap<&'static Shape, usize>,
    pending: &mut VecDeque<(&'static Shape, usize)>,
) {
    let mut seen_wrappers = HashSet::new();
    enqueue_referenced_types_inner(shape, level, &mut seen_wrappers, visited, pending);
}

fn enqueue_referenced_types_inner(
    shape: &'static Shape,
    level: usize,
    seen_wrappers: &mut HashSet<&'static Shape>,
    visited: &mut HashMap<&'static Shape, usize>,
    pending: &mut VecDeque<(&'static Shape, usize)>,
) {
    let shape = unwrap_transparent_pointers(shape);
    if !seen_wrappers.insert(shape) {
        return;
    }

    match shape.def {
        Def::Option(option) => {
            enqueue_referenced_types_inner(option.t(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::List(list) => {
            enqueue_referenced_types_inner(list.t(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::Array(array) => {
            enqueue_referenced_types_inner(array.t(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::Slice(slice) => {
            enqueue_referenced_types_inner(slice.t(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::NdArray(array) => {
            enqueue_referenced_types_inner(array.t(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::Set(set) => {
            enqueue_referenced_types_inner(set.t(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::Map(map) => {
            enqueue_referenced_types_inner(map.k(), level, seen_wrappers, visited, pending);
            enqueue_referenced_types_inner(map.v(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::Result(result) => {
            enqueue_referenced_types_inner(result.t(), level, seen_wrappers, visited, pending);
            enqueue_referenced_types_inner(result.e(), level, seen_wrappers, visited, pending);
            return;
        }
        Def::Pointer(pointer) => {
            if let Some(pointee) = pointer.pointee() {
                enqueue_referenced_types_inner(pointee, level, seen_wrappers, visited, pending);
            }
            return;
        }
        _ => {}
    }

    if let Type::User(UserType::Struct(record)) = shape.ty
        && record.kind == StructKind::Tuple
    {
        for field in record.fields {
            enqueue_referenced_types_inner(field.shape(), level, seen_wrappers, visited, pending);
        }
        return;
    }

    if is_expandable_named_type(shape) && !visited.contains_key(shape) {
        let next_index = visited.len();
        visited.insert(shape, next_index);
        pending.push_back((shape, level));
    }
}

pub(crate) fn is_expandable_named_type(shape: &'static Shape) -> bool {
    if shape.proxy.is_some() {
        return true;
    }
    if shape.is_transparent()
        && let Some(inner) = shape.inner
        && !std::ptr::eq(inner, shape)
    {
        return true;
    }

    matches!(shape.def, Def::Undefined)
        && matches!(
            shape.ty,
            Type::User(UserType::Struct(_) | UserType::Enum(_))
        )
}

/// Collect named expandable domain shapes referenced by `shape` (unwrapping
/// standard containers and tuples). If none are found (e.g. a bare scalar or
/// `Vec<String>`), returns an empty list so callers can keep `shape` itself.
pub(crate) fn collect_named_domain_shapes(shape: &'static Shape) -> Vec<&'static Shape> {
    let mut visited = HashMap::new();
    let mut pending = VecDeque::new();
    enqueue_referenced_types(shape, 0, &mut visited, &mut pending);
    pending.into_iter().map(|(found, _)| found).collect()
}

fn doc_summary(lines: &'static [&'static str]) -> Option<String> {
    docs_from_lines(lines)
        .summary()
        .map(str::trim)
        .filter(|summary| !summary.is_empty())
        .map(str::to_owned)
}
