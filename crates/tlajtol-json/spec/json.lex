LEFT_BRACE -> {
RIGHT_BRACE -> }
LEFT_BRACKET -> \[
RIGHT_BRACKET -> \]
COLON -> :
COMMA -> ,
TRUE -> true
FALSE -> false
NULL -> null
NUMBER -> -?0(\.[0-9]+)?([eE][+-]?[0-9]+)?
NUMBER -> -?[1-9][0-9]*(\.[0-9]+)?([eE][+-]?[0-9]+)?
STRING -> "([^"\\]|\\(["\\/bfnrt]))*"
WHITE_SPACE -> [ \t\r\n]+
