param(
    [Parameter(Mandatory = $true)]
    [string]$GrammarWasm
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$version = (Select-String '^version = "([^"]+)"' "$root/Cargo.toml").Matches[0].Groups[1].Value
$out = "$root/dist"
$cli = "$out/YaPlusPlus-$version-windows-x64"
$plugin = "$out/yaplusplus"

foreach ($dir in @("$cli/examples", "$plugin/grammars", "$plugin/languages")) {
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
}

Copy-Item "$root/target/release/yaplusplus.exe" "$cli/ya++.exe"
Copy-Item "$root/README.md" $cli
foreach ($example in @('hello', 'calculator', 'files', 'fibonacci')) {
    Copy-Item "$root/examples/$example.ya" "$cli/examples"
}
Copy-Item "$root/editors/zed/extension.toml" $plugin
Copy-Item "$root/editors/zed/target/wasm32-wasip2/release/zed_yaplusplus.wasm" "$plugin/extension.wasm"
Copy-Item "$root/editors/zed/languages/yaplusplus" "$plugin/languages" -Recurse -Force
Copy-Item "$root/editors/zed/snippets" $plugin -Recurse -Force
Copy-Item $GrammarWasm "$plugin/grammars/yaplusplus.wasm"

$archives = @("$cli.zip", "$out/YaPlusPlus-$version-zed.zip")
Compress-Archive -Path "$cli/*" -DestinationPath $archives[0] -Force
Compress-Archive -Path $plugin -DestinationPath $archives[1] -Force
Get-FileHash $archives -Algorithm SHA256 | ForEach-Object {
    '{0}  {1}' -f $_.Hash.ToLowerInvariant(), (Split-Path $_.Path -Leaf)
} | Set-Content "$out/SHA256SUMS.txt" -Encoding ASCII
