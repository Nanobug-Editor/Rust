; nanobug:rules {"members":[["function_item","*","impl_item"],["function_item","*","trait_item"],["function_signature_item","*","impl_item"],["function_signature_item","*","trait_item"]],"roles":[{"node":"!","parents":["macro_invocation"],"role":"macro"},{"parents":["attribute"],"node":"identifier","role":"attribute"},{"parents":["macro_invocation"],"field":"macro","role":"macro"},{"parents":["mod_item"],"node":"identifier","role":"module"},{"parents":["struct_item"],"field":"name","role":"struct"},{"parents":["trait_item"],"field":"name","role":"interface"},{"parents":["enum_item"],"field":"name","role":"enum"},{"parents":["enum_variant"],"field":"name","role":"enum_member"}]}
; Capture the syntax colors, fold bodies, and outline names needed by the editor.
[
  "as" "async" "await" "break" "const" "continue" "dyn" "else" "enum"
  "extern" "fn" "for" "gen" "if" "impl" "in" "let" "loop" "match" "mod"
  "move" "pub" "ref" "return" "static" "struct" "trait" "type"
  "union" "unsafe" "use" "where" "while" "yield" "macro_rules!"
  (crate) (self) (super) (mutable_specifier)
] @keyword

[(line_comment) (block_comment)] @comment
[(string_literal) (raw_string_literal) (char_literal)] @string
[(integer_literal) (float_literal) (boolean_literal)] @constant
[(type_identifier) (primitive_type)] @type
[(attribute_item) (inner_attribute_item)] @attribute
(function_item name: (_) @function)
(function_signature_item name: (_) @function)
(call_expression function: (identifier) @function)
(call_expression function: (field_expression field: (_) @function))
(call_expression function: (scoped_identifier name: (identifier) @function))
(macro_invocation macro: (identifier) @function)

[
  (block) (declaration_list) (field_declaration_list) (ordered_field_declaration_list)
  (enum_variant_list) (match_block) (use_list) (block_comment)
] @fold

(function_item name: (_) @symbol.fn)
(function_signature_item name: (_) @symbol.fn)
(struct_item name: (_) @symbol.struct)
(enum_item name: (_) @symbol.enum)
(enum_variant name: (_) @symbol.variant)
(trait_item name: (_) @symbol.trait)
(impl_item type: (_) @symbol.impl)
(mod_item name: (_) @symbol.mod)
(union_item name: (_) @symbol.union)
(type_item name: (_) @symbol.type)
(associated_type name: (_) @symbol.type)
(const_item name: (_) @symbol.const)
(static_item name: (_) @symbol.static)
(macro_definition name: (_) @symbol.macro)
