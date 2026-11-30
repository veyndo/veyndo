#!/usr/bin/env python3
"""Open, update or close the `nightly-red` (or production smoke) GitHub issue from a scheduled run."""
import argparse
import json
import os
import re
import subprocess
import sys

LABEL = 'nightly-red'
TITLE = 'Nightly verification is red'
MARKER = '<!-- nightly-alarm -->'
HINT = ('Reproduce a suite with `python3 scripts/verify_integration.py --only <name>` (see docs/testing.md).')
SUITES = re.compile(r'FAILED \d+ suites?: (.+)$', re.M)
EXIT = re.compile(r'FAILED exit \d+: (\S+)', re.M)
STAMP = re.compile(r'^\S+\t\S+(?: \S+)*\t\d{4}-\d\d-\d\dT[\d:.]+Z ?|^\d{4}-\d\d-\d\dT[\d:.]+Z ?', re.M)


def failed_suites(log):
    """Suites named by verify_integration.py: the final summary, else each failure line."""
    log = STAMP.sub('', log)
    names = []
    for line in SUITES.findall(log):
        names += [name.strip() for name in line.split(',') if name.strip()]
    if not names:
        names = EXIT.findall(log)
    return list(dict.fromkeys(names))


def gh(*args, data=None):
    result = subprocess.run(['gh', *args], input=data, capture_output=True, text=True)
    if result.returncode:
        raise SystemExit(f'gh {" ".join(args[:3])} failed: {result.stderr.strip()}')
    return result.stdout


def job_log(repo, job):
    """Newer gh refuses raw logs with colour escapes unless allowed; older gh lacks the flag."""
    try:
        return gh('api', '--allow-escape-sequences', f'repos/{repo}/actions/jobs/{job}/logs')
    except SystemExit as error:
        if 'unknown flag' not in str(error):
            raise
        return gh('api', f'repos/{repo}/actions/jobs/{job}/logs')


def failures(repo, run_id):
    """Failed or cancelled jobs with their failed steps and, from the log, failed suites."""
    pages = json.loads(gh('api', '--paginate', '--slurp', f'repos/{repo}/actions/runs/{run_id}/jobs?per_page=100'))
    jobs = [job for page in pages for job in page['jobs']]
    found = []
    for job in jobs:
        if job.get('conclusion') not in ('failure', 'cancelled', 'timed_out'):
            continue
        steps = [step['name'] for step in job.get('steps') or []
                 if step.get('conclusion') in ('failure', 'cancelled', 'timed_out')]
        try:
            log = job_log(repo, job['id'])
        except SystemExit as error:
            print(f'::warning::No log for job {job["name"]}: {error}', flush=True)
            log = ''
        found.append({'name': job['name'], 'url': job['html_url'], 'conclusion': job['conclusion'],
                      'steps': steps, 'suites': failed_suites(log)})
    return found


def body(repo, run_url, sha, jobs, server='https://github.com', workflow='verification', hint=HINT):
    suites = [(suite, job) for job in jobs for suite in job['suites']]
    lines = [f'{MARKER}<!-- suites={",".join(sorted({suite for suite, _ in suites}))} -->',
             f'The scheduled {workflow} run failed: {run_url}', '',
             f'Commit: [`{sha[:12]}`]({server}/{repo}/commit/{sha})', '']
    if suites:
        lines += ['### Failing suites', '']
        for suite, job in suites:
            name = f'[`{suite}`]({server}/{repo}/blob/{sha}/{suite})' if '/' in suite else f'`{suite}`'
            lines.append(f'- {name} in [{job["name"]}]({job["url"]})')
        lines.append('')
    lines += ['### Failed jobs', '']
    for job in jobs or [{'name': 'unknown', 'url': run_url, 'conclusion': 'failure', 'steps': [], 'suites': []}]:
        detail = f' (steps: {", ".join(job["steps"])})' if job['steps'] else ''
        lines.append(f'- [{job["name"]}]({job["url"]}): {job["conclusion"]}{detail}')
    lines += ['', 'This issue is updated by every red scheduled run and closed by the next green one. ' + hint]
    return '\n'.join(lines)


def open_issue(repo, label, title):
    """The open alarm issue by label, or by exact title for the issue opened before the label existed.

    The REST issue list is read directly: search and the GraphQL label filter lag behind a just
    created issue, which would open a duplicate on the next run."""
    pages = json.loads(gh('api', '--paginate', '--slurp', f'repos/{repo}/issues?state=open&per_page=100'))
    issues = [issue for page in pages for issue in page if 'pull_request' not in issue]
    for match in (lambda issue: label in {item['name'] for item in issue['labels']},
                  lambda issue: issue['title'] == title):
        found = sorted(issue['number'] for issue in issues if match(issue))
        if found:
            return found[0]
    return None


def report(args):
    run_url = f'{args.server}/{args.repo}/actions/runs/{args.run_id}'
    text = body(args.repo, run_url, args.sha, failures(args.repo, args.run_id), args.server,
                args.workflow, args.hint or HINT)
    gh('label', 'create', args.label, '--repo', args.repo, '--force', '--color', 'b60205',
       '--description', f'The scheduled {args.workflow} run is failing')
    number = open_issue(args.repo, args.label, args.title)
    if number:
        previous = json.loads(gh('issue', 'view', str(number), '--repo', args.repo, '--json', 'body'))['body']
        gh('issue', 'edit', str(number), '--repo', args.repo, '--add-label', args.label, '--body-file', '-', data=text)
        # A frequent schedule (production smoke) comments, and so notifies, only when the failures change.
        if not args.comment_on_change or text.splitlines()[0] not in previous:
            gh('issue', 'comment', str(number), '--repo', args.repo, '--body-file', '-',
               data=f'Still red: {run_url} (commit {args.sha[:12]}). The description lists the current failures.')
        print(f'Updated issue #{number}')
    else:
        url = gh('issue', 'create', '--repo', args.repo, '--title', args.title, '--label', args.label,
                 '--body-file', '-', data=text).strip()
        print(f'Opened {url}')
    if args.summary:
        with open(args.summary, 'a') as handle:
            handle.write(text.replace(MARKER, '') + '\n')


def close(args):
    run_url = f'{args.server}/{args.repo}/actions/runs/{args.run_id}'
    number = open_issue(args.repo, args.label, args.title)
    if not number:
        print('No open nightly-red issue')
        return
    gh('issue', 'close', str(number), '--repo', args.repo, '--reason', 'completed', '--comment',
       f'The scheduled {args.workflow} run is green again: {run_url} (commit {args.sha[:12]}).')
    print(f'Closed issue #{number}')


def self_test():
    log = ('native_checks (core)\tRun integration\t2026-11-29T10:59:30.97Z FAILED exit 1: scripts/agent_evaluation.py\n'
           'native_checks (core)\tRun integration\t2026-11-29T11:19:03.25Z FAILED 2 suites: '
           'scripts/agent_evaluation.py, scripts/schema_upgrade.py\n')
    assert failed_suites(log) == ['scripts/agent_evaluation.py', 'scripts/schema_upgrade.py'], failed_suites(log)
    raw = '2026-11-29T10:59:30.97Z FAILED exit 1: scripts/browser_journeys.py\n'
    assert failed_suites(raw) == ['scripts/browser_journeys.py'], 'without a summary, each failed suite counts'
    assert failed_suites('PASS everything\nFAIL merchandising: stale recording\n') == [], 'FAIL details are no suites'
    jobs = [{'name': 'native_checks (core)', 'url': 'https://x/job/1', 'conclusion': 'failure',
             'steps': ['Real database'], 'suites': ['scripts/schema_upgrade.py']}]
    text = body('veyndo/veyndo', 'https://x/run/9', 'a' * 40, jobs)
    assert text.startswith(MARKER + '<!-- suites=scripts/schema_upgrade.py -->'), text.splitlines()[0]
    assert '/blob/' + 'a' * 40 + '/scripts/schema_upgrade.py' in text
    smoke = [{**jobs[0], 'suites': ['health']}]
    assert '- `health` in [native_checks (core)]' in body('veyndo/veyndo', 'u', 'a' * 40, smoke), 'check names link no file'
    assert '[native_checks (core)](https://x/job/1): failure (steps: Real database)' in text
    assert 'Failing suites' not in body('veyndo/veyndo', 'https://x/run/9', 'a' * 40, []), 'no empty suite list'
    print('PASS nightly alarm parses suite summaries, ignores FAIL details and links suites and jobs')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['report', 'close', 'self-test'])
    parser.add_argument('--repo', default=os.environ.get('GITHUB_REPOSITORY'))
    parser.add_argument('--run-id', default=os.environ.get('GITHUB_RUN_ID'))
    parser.add_argument('--sha', default=os.environ.get('GITHUB_SHA', ''))
    parser.add_argument('--server', default=os.environ.get('GITHUB_SERVER_URL', 'https://github.com'))
    parser.add_argument('--label', default=LABEL)
    parser.add_argument('--title', default=TITLE)
    parser.add_argument('--summary', default=os.environ.get('GITHUB_STEP_SUMMARY'))
    parser.add_argument('--workflow', default='verification', help='name used in the issue text')
    parser.add_argument('--hint', default='', help='how to reproduce, appended to the issue text')
    parser.add_argument('--comment-on-change', action='store_true',
                        help='comment on an open issue only when the failing suites change')
    args = parser.parse_args()
    if args.action == 'self-test':
        return self_test()
    if not args.repo or not args.run_id:
        sys.exit('--repo and --run-id (or GITHUB_REPOSITORY/GITHUB_RUN_ID) are required')
    (report if args.action == 'report' else close)(args)


if __name__ == '__main__':
    main()
