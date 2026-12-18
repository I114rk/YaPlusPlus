(comment) @comment
(string) @string
(number) @number
(boolean) @boolean
(null) @constant.builtin

["using" "fn" "var" "let" "const" "if" "else" "for" "in" "while" "return" "continue" "break"] @keyword
["+" "-" "*" "/" "%" "=" "+=" "-=" "*=" "/=" "%=" "++" "--" "==" "!=" "!" "<" ">" "<=" ">=" "&&" "||"] @operator
["{" "}" "(" ")" "[" "]"] @punctuation.bracket
["," ";" "."] @punctuation.delimiter

(using_directive (identifier) @type)
(function_declaration name: (identifier) @function)
(parameters (identifier) @variable.parameter)
(call_expression function: (identifier) @function)
(call_expression function: (member_expression member: (identifier) @function))
(member_expression (identifier) @type (#match? @type "^(Console|Math|File)$"))
(member_expression member: (identifier) @property)
(variable_declaration "const" name: (identifier) @constant)
(identifier) @variable
