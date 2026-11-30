"""Reference values for the Bishop tests, computed independently of the Rust code.

Pure Python, no slices as in the package: the sliding body is integrated
over thin vertical strips with the exact arc of the circle as its base.

1. phi = 0 slopes: for a constant undrained shear strength the factor of
   safety of a circle follows from one moment equation,
   F = su * R * L / |M|, with L the arc length and M the moment of the
   weight about the centre. The lowest F over all circles gives the
   stability number N = gamma * H * F / su (Taylor, 1937, gives 3.83 for a
   vertical cut).
2. A drained slope with a phreatic line on one fixed circle: Bishop's
   simplified method written out, with the two limits of the D-Stability
   manual 2024.01 (section 7.3.2 and equation 7.19).

Run:  python3 reference.py     (writes reference.csv and prints it)
"""

import math

GAMMA_W = 9.81


def surface_at(pts, x):
    """Elevation of the surface; at a vertical step the value right of it."""
    if x < pts[0][0]:
        return pts[0][1]
    for (x1, y1), (x2, y2) in zip(pts, pts[1:]):
        if x1 <= x < x2:
            return y1 + (y2 - y1) * (x - x1) / (x2 - x1)
    return pts[-1][1]


def arc(xc, yc, r, x):
    return yc - math.sqrt(max(r * r - (x - xc) ** 2, 0.0))


def body(pts, xc, yc, r, n=1000):
    """Ends (a, b) of the stretch where the arc lies below the surface.

    A circle through the toe of a steep slope cuts off two bodies that
    touch at the toe; the one with the largest area counts.
    """
    lo, hi = max(xc - r, pts[0][0]), min(xc + r, pts[-1][0])
    if hi <= lo:
        return None
    depth = lambda x: surface_at(pts, x) - arc(xc, yc, r, x)
    xs = [lo + (hi - lo) * i / n for i in range(n + 1)]
    d = [depth(x) for x in xs]

    def root(x0, x1):
        # bisection on the sign of the depth; at a step it ends on the step
        s0 = depth(x0) > 0
        for _ in range(60):
            xm = 0.5 * (x0 + x1)
            if (depth(xm) > 0) == s0:
                x0 = xm
            else:
                x1 = xm
        return 0.5 * (x0 + x1)

    best, best_area, start = None, 0.0, None
    for i in range(n + 1):
        inside = d[i] > 0
        if inside and start is None:
            start, first = (xs[i] if i == 0 else root(xs[i - 1], xs[i])), i
            at_edge = i == 0
        if start is not None and (not inside or i == n):
            end = xs[i] if inside else root(xs[i - 1], xs[i])
            ok = not at_edge and not (inside and i == n)
            # of several bodies the one with the largest area counts
            area = sum(d[first:i]) * (hi - lo) / n
            if ok and area > best_area:
                best, best_area = (start, end), area
            start = None
    return best


def strips(pts, a, b, n):
    """Strip mids and widths, with boundaries on the surface vertices."""
    cuts = sorted({a, b, *[p[0] for p in pts if a < p[0] < b]})
    out = []
    for x0, x1 in zip(cuts, cuts[1:]):
        m = max(1, int(round(n * (x1 - x0) / (b - a))))
        w = (x1 - x0) / m
        out.extend((x0 + (i + 0.5) * w, w) for i in range(m))
    return out


def phi0_factor(pts, gamma, su, xc, yc, r, n=4000, toe=None):
    """F = su R L / |M| for one circle.

    With `toe` the circle is one through the toe and the body is the part
    on the high side of it only, also when the arc goes on below the low
    ground: the slip surface ends at the toe. That is the limit of circles
    that come out just above the toe, and Taylor's toe circle.
    """
    if toe is None:
        ends = body(pts, xc, yc, r, 4000 if n > 4000 else 1000)
        if ends is None:
            return None
        a, b = ends
    else:
        top = pts[-1][1]
        # the centre must lie above the crest, or the lower half of the
        # circle ends inside the soil
        if yc < top or r <= yc - top or xc + r >= pts[-1][0]:
            return None
        a, b = toe[0], xc + math.sqrt(r * r - (top - yc) ** 2)
        if b <= a or xc - r > a:
            return None
    moment = 0.0
    for x, w in strips(pts, a, b, n):
        h = surface_at(pts, x) - arc(xc, yc, r, x)
        if toe is not None and h < -1e-9:
            return None  # the arc comes above the slope on its way
        moment += gamma * h * w * (x - xc)
    if abs(moment) < 1e-9:
        return None
    asin = lambda v: math.asin(max(-1.0, min(1.0, v)))
    length = r * (asin((b - xc) / r) - asin((a - xc) / r))
    return su * r * length / abs(moment)


def minimise(f, start, steps):
    """Pattern search: try plus and minus a step in every coordinate, halve the steps when nothing improves."""
    x, fx = list(start), f(start)
    steps = list(steps)
    while max(steps) > 1e-7:
        improved = False
        for i in range(len(x)):
            for sign in (1.0, -1.0):
                trial = list(x)
                trial[i] += sign * steps[i]
                ft = f(trial)
                if ft is not None and ft < fx - 1e-13:
                    x, fx, improved = trial, ft, True
        if not improved:
            steps = [0.5 * s for s in steps]
    return x, fx


def slope(beta_deg, height=10.0):
    """Toe at (20, 0), crest to the right, 60 m of ground on either side."""
    run = height / math.tan(math.radians(beta_deg)) if beta_deg < 90 else 0.0
    return [(-40.0, 0.0), (20.0, 0.0), (20.0 + run, height), (20.0 + run + 60.0, height)]


def phi0_case(beta, base=None, gamma=18.0, su=50.0, height=10.0):
    """Lowest factor of safety over all circles.

    Two families, each with two free parameters: circles through the toe
    that end there (the critical one of a steep slope), and, with a firm
    base, circles that touch the base.
    """
    pts = slope(beta, height)
    toe = (20.0, 0.0)

    def f(p, n=600):
        xc, yc, r = p
        if r <= 0.5 or (base is not None and yc - r < base - 1e-9):
            return None
        return phi0_factor(pts, gamma, su, xc, yc, r, n)

    def f_toe(q, n=600):
        r = math.hypot(q[0] - toe[0], q[1] - toe[1])
        if base is not None and q[1] - r < base - 1e-9:
            return None
        return phi0_factor(pts, gamma, su, q[0], q[1], r, n, toe=toe)

    # (function of the free parameters, the circle they stand for, toe circle or not)
    families = [(f_toe, lambda q: [q[0], q[1], math.hypot(q[0] - toe[0], q[1] - toe[1])], True)]
    if base is not None:
        families.append((lambda q: f([q[0], q[1], q[1] - base]), lambda q: [q[0], q[1], q[1] - base], False))
    best = None
    for g, circle, is_toe in families:
        for xc0 in (12.0, 16.0, 20.0, 26.0):
            for yc0 in (8.0, 12.0, 18.0, 26.0):
                if g([xc0, yc0]) is None:
                    continue
                q, fq = minimise(g, [xc0, yc0], [1.0, 1.0])
                if best is None or fq < best[1]:
                    best = (circle(q), fq, is_toe)
    p, _, is_toe = best
    fs = phi0_factor(pts, gamma, su, *p, n=20000, toe=toe if is_toe else None)
    return p, fs, gamma * height * fs / su, is_toe


def bishop_case():
    """Slope 1:2, 10 m high (the outline of ACADS problem 1), with water."""
    pts = [(20.0, 25.0), (30.0, 25.0), (50.0, 35.0), (70.0, 35.0)]
    water = [(20.0, 24.0), (30.0, 24.0), (50.0, 30.0), (70.0, 32.0)]
    c, phi, g_unsat, g_sat = 5.0, 25.0, 18.0, 20.0
    xc, yc, r = 33.0, 46.0, 22.0
    tan_phi = math.tan(math.radians(phi))
    a, b = body(pts, xc, yc, r)
    data = []
    for x, w in strips(pts + water, a, b, 40000):
        yb, top, yw = arc(xc, yc, r, x), surface_at(pts, x), surface_at(water, x)
        wet = max(min(yw, top) - yb, 0.0)
        sigma_v = g_sat * wet + g_unsat * (top - yb - wet)
        u = GAMMA_W * max(yw - yb, 0.0)
        # the body slides to the left: the driving angle is that of the arc
        alpha = math.atan((x - xc) / math.sqrt(r * r - (x - xc) ** 2))
        data.append((x, w, sigma_v, u, alpha))
    driving = sum(sv * w * (x - xc) for x, w, sv, u, alpha in data)
    fs = 1.0
    for _ in range(200):
        resisting = 0.0
        for x, w, sv, u, alpha in data:
            limit = 0.5 * math.atan(tan_phi / fs) - math.pi / 4
            tan_a = math.tan(max(alpha, limit))
            tau = (c + (sv - u) * tan_phi) / (1.0 + tan_a * tan_phi / fs)
            if (sv - u) - tau / fs * tan_a < 0.0:
                tau = c
            resisting += r * tau * w / math.cos(alpha)
        new = resisting / driving
        if abs(new - fs) < 1e-12:
            break
        fs = new
    return (xc, yc, r), fs, driving


if __name__ == "__main__":
    rows = ["case,xc,yc,r,factor_of_safety,stability_number,kind"]
    for name, beta, base in [("phi0_90", 90, None), ("phi0_75", 75, None), ("phi0_60", 60, None), ("phi0_30_base_5", 30, -5.0)]:
        p, fs, n, is_toe = phi0_case(beta, base)
        rows.append(f"{name},{p[0]:.4f},{p[1]:.4f},{p[2]:.4f},{fs:.5f},{n:.4f},{'toe circle' if is_toe else 'touches the base'}")
    p, fs, driving = bishop_case()
    rows.append(f"bishop_water,{p[0]:.4f},{p[1]:.4f},{p[2]:.4f},{fs:.5f},,fixed circle")
    text = "\n".join(rows) + "\n"
    with open(__file__.replace("reference.py", "reference.csv"), "w") as fh:
        fh.write("# Written by reference.py. phi0_*: gamma 18, su 50, H 10, toe at (20, 0).\n" + text)
    print(text)
