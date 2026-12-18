// The editor permits incomplete statements while typing. The compiler checks
// newline/semicolon boundaries and the validity of assignment targets.
const args = rule => optional(seq(rule, repeat(seq(",", rule)), optional(",")));

module.exports = grammar({
  name: "yaplusplus",
  extras: $ => [/\s/, $.comment],
  word: $ => $.identifier,
  rules: {
    source_file: $ => repeat($._statement),
    _statement: $ => choice(
      ";", $.using_directive, $.function_declaration, $.if_statement,
      $.while_statement, $.for_statement, $.return_statement, "break",
      "continue", $._simple,
    ),
    _simple: $ => choice($.variable_declaration, $.assignment, $._expression),
    using_directive: $ => seq("using", $.identifier, repeat(seq(".", $.identifier))),
    function_declaration: $ => seq(
      "fn", field("name", $.identifier), $.parameters, field("body", $.block),
    ),
    parameters: $ => seq("(", args($.identifier), ")"),
    variable_declaration: $ => seq(
      choice("var", "let", "const"), field("name", $.identifier), "=", $._expression,
    ),
    assignment: $ => seq(choice($.identifier, $.index_expression),
      choice("++", "--", seq(choice("=", "+=", "-=", "*=", "/=", "%="), $._expression))),
    block: $ => seq("{", repeat($._statement), "}"),
    if_statement: $ => seq("if", $._expression, $.block,
      optional(seq("else", choice($.block, $.if_statement)))),
    while_statement: $ => seq("while", $._expression, $.block),
    for_statement: $ => seq("for", choice(
      $.iteration, seq("(", $.iteration, ")"),
      seq("(", $._simple, ";", $._expression, ";", $._simple, ")"),
    ), $.block),
    iteration: $ => seq(optional(choice("var", "let")), $.identifier, "in", $._expression),
    return_statement: $ => prec.right(seq("return", optional($._expression))),
    _expression: $ => choice(
      $.identifier, $.number, $.string, $.boolean, $.null, $.list,
      $.call_expression, $.member_expression, $.index_expression,
      $.binary_expression, $.unary_expression, $.parenthesized_expression,
    ),
    parenthesized_expression: $ => seq("(", $._expression, ")"),
    list: $ => seq("[", args($._expression), "]"),
    call_expression: $ => prec(8, seq(
      field("function", choice($.identifier, $.member_expression)), $.arguments,
    )),
    arguments: $ => seq("(", args($._expression), ")"),
    member_expression: $ => prec.left(8, seq($._expression, ".", field("member", $.identifier))),
    index_expression: $ => prec.left(8, seq($._expression, "[", $._expression, "]")),
    unary_expression: $ => prec(7, seq(choice("!", "-"), $._expression)),
    binary_expression: $ => choice(...[
      ["||"], ["&&"], ["==", "!="], ["<", ">", "<=", ">="], ["+", "-"], ["*", "/", "%"],
    ].map((ops, i) => prec.left(i + 1, seq($._expression, choice(...ops), $._expression)))),
    boolean: _ => choice("true", "false"),
    null: _ => "null",
    number: _ => /[0-9]+(\.[0-9]+)?/,
    identifier: _ => /[\p{L}_][\p{L}\p{N}_]*/,
    string: _ => token(choice(/"([^"\\\r\n]|\\.)*"/, /'([^'\\\r\n]|\\.)*'/)),
    comment: _ => token(choice(seq("//", /[^\n]*/), seq("/*", /[^*]*\*+([^/*][^*]*\*+)*/, "/"))),
  },
});
