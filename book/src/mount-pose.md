# The pose of a mounting face

**Question.** A finite element solver returns the displacement of thousands of nodes. A camera model needs one rotation and one
translation. How is one reduced to the other?

## A bent face has no pose

The face on which a camera sits also expands and bends. No rigid motion describes that exactly, so "the" pose of the face is a definition:
the rigid motion that fits best, for a stated region and stated weights. What it leaves over is a result too. A large remainder says
that the face has warped and that the pose means little.

## Approaches

**Rigid alignment of two point sets.** Find rotation $R$ and translation $t$ that minimise $\sum_i w_i \lVert R\,p_i + t - q_i\rVert^2$
between the original nodes $p_i$ and the displaced ones $q_i$. Closed solutions use a singular value decomposition ([Kabsch,
1976](references.md#kabsch-1976); [Arun et al., 1987](references.md#arun-1987)) or quaternions ([Horn, 1987](references.md#horn-1987)). Horn also
treats weights. [Umeyama (1991)](references.md#umeyama-1991) adds a scale and handles the case that matters here: the points of a *flat* face span
only two dimensions, and the usual rule against reflections has to be replaced by another one.

**Linearised fit.** Thermal rotations are below a milliradian. With $r_i$ the position relative to the weighted centroid and $u_i$ the
displacement, the translation is the weighted mean of $u_i$, and the small rotation $\omega$ solves a 3 × 3 system:

$$\Big(\sum_i w_i\, [r_i]_\times^{\mathsf T} [r_i]_\times\Big)\, \omega = \sum_i w_i\; r_i \times u_i .$$

[Klimchik et al. (2013)](references.md#klimchik-2013) use this form (with equal weights) to extract stiffness from finite element fields. They find it as
accurate as the decomposition and less sensitive to rounding.

**Averaging elements of the solver.** Structural solvers offer an averaging constraint, often called RBE3. Its definition in
[code_aster](references.md#code-aster-rbe3) shows that it is the same weighted least-squares fit. The choice between them is a matter of
convenience, not of accuracy.

**A plane through the face** ([Jiang et al., 2024](references.md#jiang-2024)). It gives two rotations and one translation, but not the rotation about the
normal or the motion in the plane.

## The weights matter

Meshes are finer near holes and edges. If all nodes count the same, the fine region dominates. We bent a square face of 20 mm symmetrically,
with a curvature of 0.0096 per metre (2 K across 5 mm of aluminium), so that its true rotation is zero, and meshed the outer quarter on one side ten times finer than the rest (*computed here*):

| Weights | False rotation |
|---|---|
| every node counts the same | 12.8 µrad |
| each node counts with its share of the area | 0.4 µrad |

None of the publications we read gives a rule for the weights. Structural solvers leave the choice to the user.

**Our choice.** The linearised fit as an integral over the face: the sums run over the integration points of the surface elements, whose weights are positive and add up to the area, and the
displacement is interpolated there. Giving each node the integral of its shape function looks equivalent, but for quadratic triangles this weight is zero at the corners, and for some quadrilaterals
it is negative. The result always includes the remaining deformation as a root mean square value.

## What the covariance of the fit does not tell

Fitting formulas come with a covariance that assumes random, independent errors at the points. The remainder of a warped face is
not random. It has a smooth shape, and a finer mesh does not reduce it. The covariance would shrink with the number of nodes and suggest a
precision that does not exist. We therefore report the remainder itself and not a covariance derived from it.

## Only relative poses are meaningful

A finite element model must be held somewhere, or it would float. Holding it in a different place adds a rigid motion to the whole result.
The motion of one camera is therefore arbitrary. The motion of one camera *relative to another*, or to a stated reference surface, is not, as long as the
support adds no force. Six suitable constraints (the 3-2-1 scheme) hold a body without stressing it.
