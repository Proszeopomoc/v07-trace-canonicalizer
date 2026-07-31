# Security

Trace files and archives are untrusted input. The decoder validates all lengths,
permutation sizes and final SHA-256. Set conservative span limits when processing
untrusted traces because reachability and normalization are super-linear.
