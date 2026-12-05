# 构建生产前端和 Rust 发布程序，然后运行本机发布产物。
# 启动路径在下方统一设置；不读取或打包开发 .env，不在脚本中存放密钥。
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$repository = Split-Path -Parent $PSScriptRoot

# 唯一的文件位置环境变量；主目录内使用固定的配置和数据布局。
$env:MYRROR_HOME = $repository

Push-Location $repository
try {
    foreach ($command in @('cargo', 'node')) {
        if (-not (Get-Command $command -ErrorAction SilentlyContinue)) {
            throw "Required command is unavailable: $command"
        }
    }

    $cli = Join-Path $repository 'apps/desktop/node_modules/@tauri-apps/cli/tauri.js'
    if (-not (Test-Path -LiteralPath $cli -PathType Leaf)) {
        throw 'Install frontend dependencies first: npm --prefix apps/desktop ci'
    }

    # Cargo metadata respects CARGO_TARGET_DIR; an explicit native target also
    # prevents a configured cross-compilation target from producing an unlaunchable app.
    $metadataJson = & cargo metadata --no-deps --offline --locked --format-version 1
    if ($LASTEXITCODE -ne 0) {
        throw 'Unable to read Cargo workspace metadata.'
    }
    $metadata = ($metadataJson -join "`n") | ConvertFrom-Json

    $version = & cargo -vV
    if ($LASTEXITCODE -ne 0) {
        throw 'Unable to determine the native Rust target.'
    }
    $hostLine = $version | Where-Object { $_ -match '^host: ' } | Select-Object -First 1
    if (-not $hostLine) {
        throw 'Cargo did not report a native target.'
    }
    $nativeTarget = $hostLine.Substring(6).Trim()

    Write-Host 'Building the production frontend and Rust release application...'
    Push-Location (Join-Path $repository 'apps/desktop')
    try {
        & node $cli build --no-bundle --target $nativeTarget -- --locked
        if ($LASTEXITCODE -ne 0) {
            throw 'Release build failed; the application was not started.'
        }
    }
    finally {
        Pop-Location
    }

    $binaryName = if ($nativeTarget -match 'windows') { 'desktop.exe' } else { 'desktop' }
    $binary = Join-Path $metadata.target_directory "$nativeTarget/release/$binaryName"
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
        throw 'The release executable was not found after the build.'
    }

    Write-Host 'Starting the release application...'
    $application = Start-Process -FilePath $binary -WorkingDirectory $repository -PassThru -Wait
    exit $application.ExitCode
}
finally {
    Pop-Location
}
