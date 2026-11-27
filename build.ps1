# Gera e instala o APK sem Gradle. Uso: ver README
param(
    [switch]$Install,
    [switch]$SetHome,
    [string]$Device,
    [switch]$X86 # inclui x86_64, pra rodar no emulador
)
$ErrorActionPreference = 'Continue' # 'Stop' quebra com o progresso que o cargo escreve no stderr
Set-Location $PSScriptRoot

$Package = 'dev.crutv'
$Api = 36
$MinApi = 26 # Android 8

# Roda um comando e para tudo se ele falhar
function Step([string]$name, [scriptblock]$cmd) {
    & $cmd
    if ($LASTEXITCODE) { throw "$name falhou" }
}

# javac/keytool: pelo PATH ou pela pasta do Java
function Find-JdkTool([string]$name) {
    $cmd = (Get-Command $name -ErrorAction SilentlyContinue).Source
    if ($cmd) { return $cmd }
    $javaHome = (java -XshowSettings:properties -version 2>&1 | ForEach-Object { "$_" } |
        Select-String 'java.home').ToString().Split('=')[1].Trim()
    return "$javaHome\bin\$name.exe"
}

# SDK, NDK e build-tools (pega a versão mais nova instalada)
$sdk = @($env:ANDROID_HOME, $env:ANDROID_SDK_ROOT, "$env:LOCALAPPDATA\Android\Sdk") |
Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $sdk) { throw 'Android SDK não encontrado. Defina ANDROID_HOME.' }
if (-not $env:ANDROID_NDK_HOME) {
    $env:ANDROID_NDK_HOME = (Get-ChildItem "$sdk\ndk" -Directory | Sort-Object Name | Select-Object -Last 1).FullName
}
$bt = (Get-ChildItem "$sdk\build-tools" -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1).FullName
$jar = "$sdk\platforms\android-$Api\android.jar"
$adb = "$sdk\platform-tools\adb.exe"

$out = "$PSScriptRoot\build"
Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$out\lib" | Out-Null

# 1. Rust -> .so (TVs 64 e 32 bits)
$abis = @('-t', 'arm64-v8a', '-t', 'armeabi-v7a')
if ($X86) { $abis += @('-t', 'x86_64') }
Step 'cargo ndk' { cargo ndk @abis -P $MinApi -o "$out\lib" build --release }

# 2. Manifesto + tema -> APK base
Step 'aapt2 compile' { & "$bt\aapt2.exe" compile --dir res -o "$out\res.zip" }
Step 'aapt2 link' {
    & "$bt\aapt2.exe" link -o "$out\base.apk" --manifest AndroidManifest.xml -I $jar `
        --min-sdk-version $MinApi --target-sdk-version $Api "$out\res.zip"
}

# 2b. Java (KeepAlive) -> classes.dex
$javac = Find-JdkTool javac
New-Item -ItemType Directory -Force "$out\classes", "$out\dex" | Out-Null
$javaSrc = @(Get-ChildItem java -Recurse -Filter *.java | ForEach-Object { $_.FullName })
Step 'javac' { & $javac -source 17 -target 17 -classpath $jar -d "$out\classes" @javaSrc }
$classFiles = @(Get-ChildItem "$out\classes" -Recurse -Filter *.class | ForEach-Object { $_.FullName })
Step 'd8' { & "$bt\d8.bat" --release --min-api $MinApi --lib $jar --output "$out\dex" @classFiles }

# 3. Põe as .so (sem compressão) e o classes.dex no APK
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open("$out\base.apk", 'Update')
try {
    Get-ChildItem "$out\lib" -Recurse -Filter *.so | ForEach-Object {
        $entry = "lib/$($_.Directory.Name)/$($_.Name)"
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $_.FullName, $entry, 'NoCompression') | Out-Null
    }
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$out\dex\classes.dex", 'classes.dex') | Out-Null
}
finally { $zip.Dispose() }

# 4. Alinha e assina (a chave de debug é criada na primeira vez)
Step 'zipalign' { & "$bt\zipalign.exe" -f -P 16 4 "$out\base.apk" "$out\aligned.apk" }
$ks = "$PSScriptRoot\debug.keystore"
if (-not (Test-Path $ks)) {
    $keytool = Find-JdkTool keytool
    Step 'keytool' {
        & $keytool -genkeypair -keystore $ks -storepass android -keypass android -alias crutv `
            -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=crutv' | Out-Null
    }
}
Step 'apksigner' { & "$bt\apksigner.bat" sign --ks $ks --ks-pass pass:android --out "$out\crutv.apk" "$out\aligned.apk" }
Write-Host "OK: build\crutv.apk ($([math]::Round((Get-Item "$out\crutv.apk").Length / 1KB)) KB)"

if (-not ($Install -or $SetHome)) { return }

# -Device: IP da TV (depuração pela rede) ou serial do adb (ex.: emulator-5554)
if (-not $Device) { throw 'Passe o aparelho: -Device 192.168.0.50 ou -Device emulator-5554' }
if ($Device -match '^\d+(\.\d+){3}$') { $Device += ':5555' }
if ($Device -match ':\d+$') {
    $c = (& $adb connect $Device 2>&1 | Out-String).Trim()
    if ($c -notmatch 'connected to') { throw "Não conectou em $Device`: $c" }
}
if ((& $adb -s $Device get-state 2>&1 | Out-String).Trim() -ne 'device') {
    Write-Host 'Aceite "Permitir depuração USB?" na TV...'
    & $adb -s $Device wait-for-device
}

if ($Install) {
    Step 'adb install' { & $adb -s $Device install -r "$out\crutv.apk" }
    & $adb -s $Device shell appops set $Package GET_USAGE_STATS allow # ordenar por usados recentemente
    & $adb -s $Device shell am start -n "$Package/android.app.NativeActivity" | Out-Null
}
if ($SetHome) {
    & $adb -s $Device shell cmd package set-home-activity "$Package/android.app.NativeActivity"
    & $adb -s $Device shell input keyevent KEYCODE_HOME
}
