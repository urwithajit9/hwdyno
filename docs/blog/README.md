# hwdyno blog

Tutorial posts about the design of hwdyno. The project is in early development: only the data model exists, and the posts describe the planned design for the rest. Read them in this order.

1. [Know your machine: why hwdyno measures instead of guessing](01-why-hwdyno.md): the problem, use cases, goals and non-goals, and the workspace layout.
2. [Every number has a source: provenance, seams and fixtures](02-design-provenance-and-seams.md): `Sourced<T>`, the data-model rules, GPU detection order and the four testing seams.
3. [Measuring memory bandwidth honestly in Rust](03-measuring-memory-bandwidth.md): STREAM-style kernels, working-set sizing, thread harness and accuracy rules.
