
# Resolve aliases already present, including aliases that point to other aliases.
$aliases = @(Get-Alias)
do {
    $count = $commandNames.Count
    foreach ($alias in $aliases) {
        if ($commandNames -notcontains $alias.Name -and
            $commandNames -contains ($alias.Definition -split '[/\\]')[-1]) {
            $commandNames += $alias.Name
        }
    }
} while ($commandNames.Count -ne $count)

Register-ArgumentCompleter -Native -CommandName $commandNames -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    function New-FigueCompletion([string]$value, $type, [string]$help) {
        if (!$value) { return }
        $comparison = [StringComparison]::OrdinalIgnoreCase
        if ($type -eq 'ParameterName' -and !$value.StartsWith('--')) {
            $comparison = [StringComparison]::Ordinal
        }
        if (!$value.StartsWith($word, $comparison)) {
            if (!$inShapes -or $type -ne 'ParameterValue' -or
                !(($value -split '::')[-1]).StartsWith($word, $comparison)) { return }
        }
        $text = $attached + $value
        if ($text -cnotmatch '\A[A-Za-z0-9_.:+/=-]+\z') {
            $escaped = [System.Management.Automation.Language.CodeGeneration]::EscapeSingleQuotedStringContent($text)
            $text = "'" + $escaped + "'"
        }
        if (!$help) { $help = $value }
        [System.Management.Automation.CompletionResult]::new($text, $value, $type, $help)
    }

    # Shadow individual spellings at each level. Figue distinguishes -v and -V.
    $flags = [System.Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
    $level = $root
    $enter = $true
    $pending = $null
    $attached = ''
    $afterDash = $false
    $inShapes = $false
    $elements = $commandAst.CommandElements

    # Skip the executable. Include one final iteration for a new, empty word.
    for ($i = 1; $i -le $elements.Count; $i++) {
        if ($enter) {
            $position = 0
            foreach ($flag in $level.Flags) {
                foreach ($name in $flag.Names) { $flags[$name] = $flag }
            }
            $enter = $false
        }

        $current = $true
        $word = [string]$wordToComplete
        if ($i -lt $elements.Count) {
            $element = $elements[$i]
            $extent = $element.Extent
            if ($extent.StartOffset -ge $cursorPosition) { break }
            $current = $extent.EndOffset -ge $cursorPosition
            $word = $extent.Text
            if ($extent.EndOffset -gt $cursorPosition) {
                # Re-lex only the prefix. The cursor may be inside a paired quote
                # or an attached --flag='value', including escaped apostrophes.
                $word = $word.Substring(0, $cursorPosition - $extent.StartOffset)
                $prefix = [System.Management.Automation.Language.Parser]::ParseInput(
                    'cmd ' + $word, [ref]$null, [ref]$null)
                $parts = $prefix.EndBlock.Statements[0].PipelineElements[0].CommandElements
                if ($parts.Count -gt 1) { $element = $parts[1] } else { $element = $null }
            }
            # Reading the AST value unquotes literals without evaluating expressions.
            if ($element -is [System.Management.Automation.Language.StringConstantExpressionAst] -or
                $element -is [System.Management.Automation.Language.ExpandableStringExpressionAst]) {
                $word = $element.Value
            }
        }

        if ($null -ne $pending) {
            if ($pending.Mode -eq 'config-bool') {
                # Dotted config bools consume a separate word only for a bool literal.
                if ($current) {
                    foreach ($value in $pending.Choices) { New-FigueCompletion $value ParameterValue $pending.Help }
                }
                $pending = $null
                if (!$current -and $word -in 'true', 'yes', 'on', '1', '', 'false', 'no', 'off', '0') { continue }
            } elseif ($pending.Mode -eq 'optional' -and $word.StartsWith('-')) {
                $pending = $null
            } elseif ($current) {
                break
            } else {
                $pending = $null
                continue
            }
        }
        if (!$afterDash -and !$current -and $word -ceq '--') {
            if ($inShapes -and $level.Commands.Count) { return }
            $afterDash = $true
            continue
        }

        if (!$afterDash -and $word.StartsWith('-') -and $word.Length -gt 1) {
            $equals = $word.IndexOf('=')
            $offset = 0
            if ($word.StartsWith('--') -or $equals -eq 2) {
                $name = $word
                if ($equals -ge 0) {
                    $name = $word.Substring(0, $equals)
                    $offset = $equals + 1
                }
                $option = $flags[$name]
            } else {
                # In a short cluster, the first value-taking option owns the rest.
                for ($j = 1; $j -lt $word.Length; $j++) {
                    $option = $flags['-' + $word[$j]]
                    if ($null -eq $option) { break }
                    if ($option.Mode -in 'required', 'optional') {
                        if ($j + 1 -lt $word.Length) { $offset = $j + 1 }
                        break
                    }
                }
            }
            if ($current) {
                if ($offset -gt 0) {
                    if ($null -eq $option) { return }
                    $pending = $option
                    $attached = $word.Substring(0, $offset)
                    $word = $word.Substring($offset)
                }
                break
            }
            if (!$offset -and $null -ne $option -and $option.Mode -in 'required', 'optional', 'config-bool') {
                $pending = $option
            }
            continue
        }
        if ($current) { break }

        if (!$afterDash -or $position -ge $level.Positionals.Count) {
            foreach ($sub in $level.Commands) {
                if ($sub.Names -cnotcontains $word -or ($afterDash -and $sub.Builtin)) { continue }
                if ($sub.Builtin) {
                    # The built-in shape parser accepts only its own options and help.
                    $flags.Clear()
                    $flags['-h'] = $flags['--help'] = @{ Mode = 'switch'; Help = 'Show help'; Choices = @() }
                    $inShapes = $true
                }
                $level = $sub.Level
                $enter = $true
                break
            }
            if ($enter) { continue }
            if (!$afterDash -and $word -ceq 'help' -and $flags.ContainsKey('--help') -and
                ($flags['--help'].Mode -eq 'bool' -or ($inShapes -and $level.Commands.Count))) { continue }
        }
        if ($position -ge $level.Positionals.Count) { return }
        if (!$level.Positionals[$position].Many) { $position++ }
    }

    if ($null -ne $pending) {
        # No schema choices for a free-form value: allow the shell's file completion.
        foreach ($value in $pending.Choices) { New-FigueCompletion $value ParameterValue $pending.Help }
        return
    }

    $hasPositional = $position -lt $level.Positionals.Count
    if (!$afterDash -or !$hasPositional) {
        foreach ($sub in $level.Commands) {
            if ($afterDash -and $sub.Builtin) { continue }
            foreach ($name in $sub.Names) { New-FigueCompletion $name Command $sub.Help }
        }
    }
    if (!$afterDash -and ($word.StartsWith('-') -or (!$word -and !$hasPositional))) {
        foreach ($name in $flags.Keys) {
            $flag = $flags[$name]
            New-FigueCompletion $name ParameterName $flag.Help
            if ($flag.Mode -in 'bool', 'config-bool' -and $name.StartsWith('--')) {
                $negative = '--no-' + $name.Substring(2)
                if (!$flags.ContainsKey($negative)) { New-FigueCompletion $negative ParameterName $flag.Help }
            }
        }
        if ($word) { return }
    }
    if ($hasPositional) {
        $arg = $level.Positionals[$position]
        $values = $arg.Choices
        if ($inShapes) { $values = $shapeNames }
        foreach ($value in $values) { New-FigueCompletion $value ParameterValue $arg.Help }
    }
}.GetNewClosure()
