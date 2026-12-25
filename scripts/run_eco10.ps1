$ErrorActionPreference = 'Continue'
Set-Location C:\Users\josem\PycharmProjects\EvolutionSim
$binary = 'C:\Users\josem\PycharmProjects\EvolutionSim\target\release\build\evolution_sim\f32374edee701d28\out\evolution_sim-f32374edee701d28.exe'
$root = 'C:\Users\josem\PycharmProjects\EvolutionSim\logs\eco10'
New-Item -ItemType Directory -Force -Path $root | Out-Null

"=== ECO-7b ten-minute replay confirmation ===" | Out-File -Encoding utf8 "$root\verifier10.txt"
python scripts\verify_reef_replay.py --minutes 10 *>> "$root\verifier10.txt"
"verifier exit: $LASTEXITCODE" | Out-File -Append -Encoding utf8 "$root\verifier10.txt"

foreach ($minutes in 10, 30) {
    foreach ($closed in 0, 1) {
        $mode = if ($closed) { 'closed' } else { 'open' }
        foreach ($seed in 42, 777, 2026) {
            $log = "$root\${mode}-$minutes-$seed.log"
            "=== $mode $minutes min seed $seed ===" | Out-File -Encoding utf8 $log
            $env:REEF_MINUTES = "$minutes"
            $env:REEF_CLOSED = "$closed"
            $env:REEF_TRACE = $null
            & $binary reef_trial --ignored --nocapture *>> $log
            "exit: $LASTEXITCODE" | Out-File -Append -Encoding utf8 $log
        }
    }
}
"DONE" | Out-File -Encoding utf8 "$root\done.txt"
