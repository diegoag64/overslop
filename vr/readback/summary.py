"""Summarize standard output from the measured build. Run inside the results directory."""
import csv
import json
import math
from pathlib import Path


def percentile(values, p):
    return sorted(values)[math.ceil(len(values) * p / 100) - 1]

def stereo(values):
    return [len(values), *(round(percentile(values, p), 3) for p in (50, 95, 99)),
            sum(x > 1000/90 for x in values)]

def measure(path):
    lines = path.read_text(encoding='utf8').splitlines()
    desktop = [list(map(int, x.split()[1:])) for x in lines if x.startswith('D ')]
    phases = [x.split(' ', 5) for x in lines if x.startswith('S ')]
    assert [x[1] for x in phases] == ['off','on'], path
    _, _, start, count, seconds, samples = phases[1]
    first, n = int(start), int(count)
    draws = desktop[first:first+n]
    assert len(draws) == n and n > 1, path
    assert all(b[0] > a[0] for a,b in zip(draws,draws[1:])), path
    sizes = {tuple(x[7:9]) for x in draws}
    assert len(sizes) == 1 and len(next(iter(sizes))) == 2, path
    # Skip the transition and sample roughly the last five or eleven seconds.
    gpu = path.with_suffix('.gpu').read_text().splitlines()[-(round(float(seconds))-1):]
    telemetry = [list(map(int, line.split(','))) for line in gpu]
    return dict(size=sizes.pop(), gpu=[x[0] for x in telemetry],
                memory=[x[1] for x in telemetry], off=json.loads(phases[0][-1]), on=json.loads(samples),
                frames=n, seconds=float(seconds),
                gaps=[(b[0]-a[0])/1000 for a,b in zip(draws,draws[1:])],
                submit=[x[2]/1000 for x in draws], show=[x[3]/1000 for x in draws],
                worker=[(x[1]+x[3])/1000 for x in draws],
                staging=draws[-1][4]-draws[0][4],
                upload=draws[-1][5]-draws[0][5],
                cpu=(draws[-1][6]-draws[0][6])/1000)

def row(group):
    def pool(key):
        return [v for r in group for v in r[key]]
    def total(key):
        return sum(r[key] for r in group)
    def pct(key,p=50):
        return round(percentile(pool(key),p),3)
    intervals=len(pool('gaps'))
    assert len({run['size'] for run in group}) == 1
    return [*group[0]['size'], *stereo(pool('off')), *stereo(pool('on')), total('frames'),
            round(total('frames')/total('seconds'),3), *[pct('gaps',p) for p in (50,95,99)],
            sum(x>25 for x in pool('gaps')),pct('submit'),pct('submit',95),pct('show'),
            pct('worker'),pct('worker',95),round(total('cpu')/intervals,3),
            total('staging'),round(total('upload')/intervals), pct('gpu'), pct('memory')]

with open('results.csv','w',newline='') as f:
    out=csv.writer(f,lineterminator='\n')
    out.writerow('preset mode pass width height off_n off_p50 off_p95 off_p99 off_over on_n on_p50 on_p95 on_p99 on_over draws fps gap_p50 gap_p95 gap_p99 gap_over25 submit_p50 submit_p95 show_p50 work_p50 work_p95 cpu_mean staging_new upload_bytes_mean gpu_pct gpu_mib'.split())
    for q in ('high','ultra'):
        for mode in 'ABC':
            group=[]
            for i in (1,2,3):
                run=measure(Path(f'{q}{mode}{i}.txt'))
                out.writerow([q,mode,i,*row([run])])
                group.append(run)
            out.writerow([q,mode,'all',*row(group)])
