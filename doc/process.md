# Process

This document says how the suite's specifications change: when a function enters [api.md](api.md),
and where the ideas for new functions come from. It governs the specs and is not part of them.

## Adding a function

1. **A test needs it.** The functions are the smallest set that the tests call. A family that needs
   a new function brings the function's definition with it.
2. **Its result is decidable.** Its definition is exact enough for the suite to decide, for any
   point, whether the result holds it. A function whose definition is not that exact is not yet
   specified.
3. **Two kernels implement it.** The function is interoperable once two independent kernels meet the
   contract on its tests. Until then it is specified but not interoperable.

## The registry

[`kernels.json`](../kernels.json) lists the kernels the suite scores officially. Each entry names
the kernel as its adapter's `hello` does, the kernel release that adapter must report, the kernel's
licence and source, and its adapter: the repository, the commit the suite's maintainers reviewed as
pass-through against [the adapter rule](contract.md#what-an-adapter-may-do), the adapter's licence,
the commands that build it, and the command that starts it, with `{dir}` for its checkout.
`reviewers` names the kernel's own maintainers who review its adapter, where they do.

An official run is `brep-conformance --kernel NAME`. The runner reads the registry it was built
with, checks the adapter out at the pinned commit, refuses a checkout with changed files, builds it,
refuses an adapter that reports another kernel or release, and records the repository and commit in
the results. The site lists only the kernels in the registry.

A merge to an adapter's repository changes no official run until a pull request here moves its pin.
The suite's maintainers review that pull request against the adapter's changes since the last pinned
commit, with the kernel's reviewers where it has them. A new kernel release moves `version` with the
adapter commit that builds it.

### An open-source kernel

- **Its licence is its own.** `license` is the SPDX expression of the licence the kernel's
  repository publishes, and `source` is that repository.
- **It declares what it includes.** A kernel that includes another project's code, copied,
  translated or ported rather than taken as a dependency, says so in its repository: which project,
  which parts, and under which licence. It carries the notices that licence requires, and its own
  licence is one that licence allows.
- **So does its adapter**, whatever the kernel's licence: code it takes from another project, the
  suite's own included, keeps that project's notices.
- **The suite does not judge a dispute.** The suite's maintainers do not audit a kernel's code. When
  someone raises a credible claim that a kernel does not meet these terms, they may pause its
  listing until the claim is resolved: they remove it from the registry, and its reports from
  [`reports.json`](../reports.json). The kernel may return with a release that meets these terms.
  A fix does not change a release already published, so the reports of releases the claim covers
  stay off unless the claim is withdrawn. The maintainers remove a kernel, with its past results,
  whenever its maintainers ask.

### A proprietary kernel

A kernel under a proprietary license enters the registry only when its owner registers it, on these
terms. The suite's maintainers decide whether to accept it.

- **The adapter is open.** It is under a permissive license, `MIT OR Apache-2.0` by preference, in a
  repository the owner maintains, with the owner among its `reviewers`. It implements the protocol
  itself and calls the kernel's public API, one call per function, under
  [the adapter rule](contract.md#what-an-adapter-may-do). A binary that answers the protocol itself
  is not accepted: the part the rule governs would be closed. Every pinned commit stays fetchable.
- **The kernel is the released product.** The library is the one the owner ships to users, not a
  build made for the suite. The adapter's build downloads it, with its header, from a fixed URL the
  owner keeps available, and checks it against a SHA-256 hash; the URL and the hash are in the
  pinned adapter commit. The suite does not mirror it. The official machine runs Ubuntu 24.04 on
  x86_64 ([bench/README.md](../bench/README.md)), so a build for that platform is required.
- **The kernel's license allows the suite.** The owner holds the rights to the kernel and its name,
  and its published license lets anyone download and run it at no cost, without signing up, for
  comparison and testing; lets anyone publish the results under the kernel's name, whatever the
  score; allows factual use of the name, a listing being no endorsement by the suite; and gives no
  warranty. The owner brings no claim against anyone for downloading it, running it or publishing
  its results. These rights cannot be revoked for a release the registry has pinned.
- **The entry.** `license` reads `Proprietary`, and `source` is `null`.
- **Removal.** The suite's maintainers may remove a proprietary kernel from the registry and the
  site, with its past results, at any time and for any reason. They remove it whenever its owner
  asks.

## Two kinds of test

- **Exact.** The definition fixes the result as a set of points. The test checks the kernel's answer
  against that set, through a closed form for its volume and area, or through the suite's own
  sample. Most tests are exact.
- **Sound.** The definition leaves the result open within limits, in places where CAD tools
  legitimately differ. The corner where fillets of unequal radii meet is one such place. The test
  checks that the kernel completes, that its result is valid and covers what was asked, and that the
  result keeps the properties every acceptable answer has. It does not check for one particular
  answer. Sound cases count in the same total as exact ones.

Behaviour no definition limits, such as how a tool names faces or which of two valid corner patches
it prefers, is not tested.

## What is out of scope

- **Annotations.** STEP's product manufacturing information (dimensions, tolerances, datums) is data
  about a part, not a set of points, so no function here defines it and no test reads it.

## Where new functions come from

The choice of what to specify next comes from what CAD users expect: the features common to
modelling tools and the functions common to kernel APIs. Those are evidence of what is standard, but
they are never the definition. Every definition in the specs is the suite's own, written as a set of
points.
