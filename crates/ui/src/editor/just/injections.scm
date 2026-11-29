; The bodies of recipes and of backticks are shell, highlighted as bash: `just` runs them with `sh`
; unless a justfile sets another shell. A recipe with a shebang of its own is left as it is.

(recipe_body
  !shebang
  (#set! injection.language "bash")
  (#set! injection.include-children)) @injection.content

(external_command
  (command_body) @injection.content
  (#set! injection.language "bash"))
